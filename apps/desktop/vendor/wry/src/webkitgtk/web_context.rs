// Copyright 2020-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! Unix platform extensions for [`WebContext`](super::WebContext).

use crate::{Error, RequestAsyncResponder};
use gtk::glib::{self, MainContext, ObjectExt};
use http::{HeaderName, HeaderValue, Request, Response as HttpResponse, header::CONTENT_TYPE};
use soup::{MessageHeaders, MessageHeadersType};
use std::{
  borrow::Cow,
  cell::RefCell,
  env::current_dir,
  path::{Path, PathBuf},
  rc::Rc,
};
use webkit2gtk::{
  ApplicationInfo, AutomationSessionExt, CookiePersistentStorage, DownloadExt, SecurityManagerExt,
  URIRequest, URIRequestExt, URISchemeRequest, URISchemeRequestExt, URISchemeResponse,
  URISchemeResponseExt, WebContext, WebContextExt as Webkit2gtkContextExt, WebView, WebViewExt,
};

/// # Safety
/// The pointer must be null or refer to an immutable NUL-terminated C string
/// that stays live for the returned borrow. The caller supplies a small limit.
unsafe fn bounded_cstr<'a>(ptr: *const std::ffi::c_char, limit: usize) -> Option<&'a [u8]> {
  if ptr.is_null() { return None; }
  // SAFETY: prior bytes were nonzero and the live string includes a terminator.
  let length = super::head::nul_within(limit, |i| unsafe { *ptr.cast::<u8>().add(i) })?;
  // SAFETY: this prefix belongs to the same live string, by caller contract.
  Some(unsafe { std::slice::from_raw_parts(ptr.cast(), length) })
}

fn request_head(request: &URISchemeRequest) -> Option<http::request::Builder> {
  use super::head::{
    HeaderBudget, MAX_HEADER_NAME, MAX_HEADER_VALUE, MAX_METHOD_BYTES, MAX_URI_BYTES,
  };
  use gtk::glib::translate::ToGlibPtr;
  use std::{mem::MaybeUninit, ptr};

  // SAFETY: WebKit returns immutable, null-terminated strings owned by the
  // live request. We finish copying the bounded URI and method in this scope.
  let (uri, method) = unsafe {
    let raw = request.to_glib_none().0;
    let uri = bounded_cstr(webkit2gtk_sys::webkit_uri_scheme_request_get_uri(raw), MAX_URI_BYTES)?;
    let method = webkit2gtk_sys::webkit_uri_scheme_request_get_http_method(raw);
    let method = if method.is_null() { b"GET".as_slice() } else { bounded_cstr(method, MAX_METHOD_BYTES)? };
    (uri, method)
  };
  let uri = std::str::from_utf8(uri).ok()?;
  let mut builder = Request::builder().uri(uri).method(method);
  let map = builder.headers_mut()?;
  if let Some(headers) = request.http_headers() {
    let mut budget = HeaderBudget::default();
    let mut iter = MaybeUninit::<soup::ffi::SoupMessageHeadersIter>::uninit();
    // SAFETY: libsoup initializes the iterator and returns borrowed C strings
    // for each field. The shared headers live throughout the loop, are never
    // mutated, and both strings are copied before advancing the iterator.
    unsafe {
      soup::ffi::soup_message_headers_iter_init(iter.as_mut_ptr(), headers.to_glib_none().0);
      loop {
        let (mut name, mut value) = (ptr::null(), ptr::null());
        if soup::ffi::soup_message_headers_iter_next(iter.as_mut_ptr(), &mut name, &mut value) == 0 {
          break;
        }
        let name = bounded_cstr(name, MAX_HEADER_NAME)?;
        let value = bounded_cstr(value, MAX_HEADER_VALUE)?;
        if !budget.charge(name.len(), value.len()) { return None; }
        map.try_insert(HeaderName::from_bytes(name).ok()?, HeaderValue::from_bytes(value).ok()?).ok()?;
      }
    }
  }
  Some(builder)
}

#[cfg(feature = "linux-body")]
fn reject_body(request: &URISchemeRequest, error: super::ingress::BodyError) {
  use super::ingress::BodyError;
  let (status, payload): (u32, &'static [u8]) = match error {
    BodyError::TooLarge => (413, br#"{"category":"INVALID_INPUT","code":"ipc.envelope_too_large","message":"The command envelope exceeds the native input limit."}"#),
    BodyError::Invalid => (400, br#"{"category":"INVALID_INPUT","code":"ipc.invalid_envelope","message":"The desktop command envelope is invalid."}"#),
    BodyError::ReadFailed => (400, br#"{"category":"RESOURCE_UNAVAILABLE","code":"ipc.read_failed","message":"The command body could not be read."}"#),
  };
  let input = gtk::gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(payload));
  let response = URISchemeResponse::new(&input, payload.len() as i64);
  response.set_status(status, None);
  response.set_content_type("application/json");
  let headers = MessageHeaders::new(MessageHeadersType::Response);
  headers.append("Content-Type", "application/json");
  headers.append("Access-Control-Allow-Origin", "*");
  headers.append("Access-Control-Expose-Headers", "Tauri-Response");
  headers.append("Tauri-Response", "error");
  response.set_http_headers(headers);
  request.finish_with_response(&response);
}

#[derive(Debug)]
pub struct WebContextImpl {
  context: WebContext,
  automation: bool,
  app_info: Option<ApplicationInfo>,
}

impl WebContextImpl {
  pub fn new(data_directory: Option<&Path>) -> Self {
    use webkit2gtk::{CookieManagerExt, WebsiteDataManager, WebsiteDataManagerExt};
    let mut context_builder = WebContext::builder();
    if let Some(data_directory) = data_directory {
      let data_manager = WebsiteDataManager::builder()
        // TODO: Consider taking a cache_directory so this can be in XDG_CACHE_HOME.
        .base_cache_directory(data_directory.to_string_lossy())
        .base_data_directory(data_directory.to_string_lossy())
        .build();
      if let Some(cookie_manager) = data_manager.cookie_manager() {
        cookie_manager.set_persistent_storage(
          &data_directory.join("cookies").to_string_lossy(),
          CookiePersistentStorage::Text,
        );
      }
      context_builder = context_builder.website_data_manager(&data_manager);
    }
    let context = context_builder.build();

    Self::create_context(context)
  }

  pub fn new_ephemeral() -> Self {
    let context = WebContext::new_ephemeral();

    Self::create_context(context)
  }

  pub fn create_context(context: WebContext) -> Self {
    let automation = false;
    context.set_automation_allowed(automation);

    // e.g. wry 0.9.4
    let app_info = ApplicationInfo::new();
    app_info.set_name(env!("CARGO_PKG_NAME"));
    app_info.set_version(
      env!("CARGO_PKG_VERSION_MAJOR")
        .parse()
        .expect("invalid wry version major"),
      env!("CARGO_PKG_VERSION_MINOR")
        .parse()
        .expect("invalid wry version minor"),
      env!("CARGO_PKG_VERSION_PATCH")
        .parse()
        .expect("invalid wry version patch"),
    );

    Self {
      context,
      automation,
      app_info: Some(app_info),
    }
  }

  pub fn set_allows_automation(&mut self, flag: bool) {
    self.automation = flag;
    self.context.set_automation_allowed(flag);
  }

  pub fn set_web_extensions_directory(&mut self, path: &Path) {
    self
      .context
      .set_web_extensions_directory(&path.to_string_lossy());
  }
}

/// [`WebContext`](super::WebContext) items that only matter on unix.
pub trait WebContextExt {
  /// The GTK [`WebContext`] of all webviews in the context.
  fn context(&self) -> &WebContext;

  /// Register a custom protocol to the web context.
  fn register_uri_scheme<F>(&mut self, name: &str, handler: F) -> crate::Result<()>
  where
    F: Fn(crate::WebViewId, Request<Vec<u8>>, RequestAsyncResponder) + 'static;

  /// Loads a URI for a [`WebView`].
  fn load_uri(&self, webview: WebView, url: String, headers: Option<http::HeaderMap>);

  /// If the context allows automation.
  ///
  /// **Note:** `libwebkit2gtk` only allows 1 automation context at a time.
  fn allows_automation(&self) -> bool;

  fn register_automation(&mut self, webview: WebView);

  fn register_download_handler(
    &mut self,
    download_started_callback: Option<Box<dyn FnMut(String, &mut PathBuf) -> bool>>,
    download_completed_callback: Option<Rc<dyn Fn(String, Option<PathBuf>, bool) + 'static>>,
  );
}

impl WebContextExt for super::WebContext {
  fn context(&self) -> &WebContext {
    &self.os.context
  }

  fn register_uri_scheme<F>(&mut self, name: &str, handler: F) -> crate::Result<()>
  where
    F: Fn(crate::WebViewId, Request<Vec<u8>>, RequestAsyncResponder) + 'static,
  {
    self.register_custom_protocol(name.to_owned())?;

    let security = self.os.context.security_manager().ok_or(Error::MissingManager)?;
    security.register_uri_scheme_as_secure(name);
    let is_ipc = name == "ipc";
    if is_ipc {
      // The release UI uses a local cross-origin fetch to ipc://localhost.
      security.register_uri_scheme_as_cors_enabled(name);
    }

    self.os.context.register_uri_scheme(name, move |request| {
      #[cfg(feature = "tracing")]
      let span = tracing::info_span!(parent: None, "wry::custom_protocol::handle", uri = tracing::field::Empty).entered();

      if let Some(http_request) = request_head(request) {
        #[cfg(feature = "tracing")]
        if let Some(uri) = http_request.uri_ref() { span.record("uri", uri.to_string()); }

        let body;
        #[cfg(feature = "linux-body")]
        {
          use gtk::gdk::prelude::InputStreamExtManual;
          use super::ingress::{check_json_shape, read_body, MAX_BODY_BYTES, MAX_JSON_PUNCTUATION};

          let is_app = is_ipc && http_request.uri_ref()
            .is_some_and(|uri| super::envelope::is_app_command(uri.path()));
          let is_json = http_request.headers_ref()
            .and_then(|h| h.get(CONTENT_TYPE))
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"));
          body = match request.http_body() {
            Some(stream) => {
              // Asset protocols serve files and have no request-body contract.
              let limit = if is_app { MAX_BODY_BYTES } else if is_ipc {
                super::envelope::ORDINARY_PAYLOAD_BYTES
              } else { 0 };
              let result = read_body(stream.into_read(), limit).and_then(|body| {
                if is_ipc && is_json {
                  check_json_shape(&body, MAX_JSON_PUNCTUATION)?;
                }
                if is_app && http_request.method_ref() == Some(&http::Method::POST) {
                  if !is_json {
                    return Err(super::ingress::BodyError::Invalid);
                  }
                  super::envelope::check_fields(&body)?;
                }
                Ok(body)
              });
              match result {
                Ok(body) => body,
                Err(error) => {
                  reject_body(request, error);
                  return;
                }
              }
            }
            None => Vec::new(),
          };
        }
        #[cfg(not(feature = "linux-body"))]
        {
          body = Vec::new();
        }

        let http_request = match http_request.body(body) {
          Ok(req) => req,
          Err(_) => {
            request.finish_error(&mut gtk::glib::Error::new(
              glib::UriError::Failed,
              "Internal server error: could not create request.",
            ));
            return;
          }
        };

        let request_ = MainThreadRequest(request.clone());
        let responder: Box<dyn FnOnce(HttpResponse<Cow<'static, [u8]>>)> =
          Box::new(move |http_response| {
            MainContext::default().invoke(move || {
              let buffer = http_response.body();
              let input = gtk::gio::MemoryInputStream::from_bytes(&gtk::glib::Bytes::from(buffer));
              let content_type = http_response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|h| h.to_str().ok());

              let response = URISchemeResponse::new(&input, buffer.len() as i64);
              response.set_status(http_response.status().as_u16() as u32, None);
              if let Some(content_type) = content_type {
                response.set_content_type(content_type);
              }

              let headers = MessageHeaders::new(MessageHeadersType::Response);
              for (name, value) in http_response.headers().into_iter() {
                headers.append(name.as_str(), value.to_str().unwrap_or(""));
              }
              response.set_http_headers(headers);
              request_.finish_with_response(&response);
            });

          });

        #[cfg(feature = "tracing")]
        let _span = tracing::info_span!("wry::custom_protocol::call_handler").entered();

        let webview_id = request
          .web_view()
          .and_then(|w| unsafe { w.data::<String>(super::WEBVIEW_ID) })
          .map(|id| unsafe { id.as_ref().clone() })
          .unwrap_or_default();

        handler(&webview_id, http_request, RequestAsyncResponder { responder });
      } else {
        request.finish_error(&mut glib::Error::new(
          glib::FileError::Exist,
          "Invalid or oversized request metadata.",
        ));
      }
    });

    Ok(())
  }

  fn load_uri(&self, webview: WebView, uri: String, headers: Option<http::HeaderMap>) {
    if let Some(headers) = headers {
      let req = URIRequest::builder().uri(&uri).build();

      if let Some(ref mut req_headers) = req.http_headers() {
        for (header, value) in headers.iter() {
          req_headers.append(
            header.to_string().as_str(),
            value.to_str().unwrap_or_default(),
          );
        }
      }

      webview.load_request(&req);
    } else {
      webview.load_uri(&uri);
    }
  }

  fn allows_automation(&self) -> bool {
    self.os.automation
  }

  fn register_automation(&mut self, webview: WebView) {
    if let (true, Some(app_info)) = (self.os.automation, self.os.app_info.take()) {
      self.os.context.connect_automation_started(move |_, auto| {
        let webview = webview.clone();
        auto.set_application_info(&app_info);

        // We do **NOT** support arbitrarily creating new webviews.
        // To support this in the future, we would need a way to specify the
        // default WindowBuilder to use to create the window it will use, and
        // possibly "default" webview attributes. Difficulty comes in for controlling
        // the owned Window that would need to be used.
        //
        // Instead, we just pass the first created webview.
        auto.connect_create_web_view(None, move |_| webview.clone());
      });
    }
  }

  fn register_download_handler(
    &mut self,
    download_started_handler: Option<Box<dyn FnMut(String, &mut PathBuf) -> bool>>,
    download_completed_handler: Option<Rc<dyn Fn(String, Option<PathBuf>, bool) + 'static>>,
  ) {
    let context = &self.os.context;

    let download_started_handler = Rc::new(RefCell::new(download_started_handler));

    context.connect_download_started(move |_context, download| {
      // Failure belongs to this download, not every download in the context.
      let failed = Rc::new(RefCell::new(false));
      let download_started_handler = download_started_handler.clone();
      download.connect_decide_destination(move |download, suggested_filename| {
        if let Some(uri) = download.request().and_then(|req| req.uri()) {
          let uri = uri.to_string();

          if let Some(download_started_handler) = download_started_handler.borrow_mut().as_mut() {
            let mut download_destination =
              dirs::download_dir().unwrap_or_else(|| current_dir().unwrap_or_default());

            let (mut suggested_filename, ext) = suggested_filename
              .split_once('.')
              .map(|(base, ext)| (base, format!(".{ext}")))
              .unwrap_or((suggested_filename, "".to_string()));

            // For `data:` downloads, webkitgtk will suggest to use the raw data as the filename if the dev provided no name,
            // for example `"data:attachment/text,sometext"` will result in `text,sometext` but longer data URLs will
            // result in a cut-off filename, which makes it hard to predict reliably.
            // TODO: If this keeps causing problems, just remove it and use whatever file name webkitgtk suggests.
            if uri.starts_with("data:") {
              if let Some((_, uri_stripped)) = uri.split_once('/') {
                if let Some((uri_stripped, _)) = uri_stripped.split_once(',') {
                  if suggested_filename.starts_with(&format!("{uri_stripped},")) {
                    suggested_filename = "Unknown";
                  }
                }
              }
            }

            download_destination.push(format!("{suggested_filename}{ext}"));

            // WebView2 does not overwrite files but appends numbers
            let mut counter = 1;
            while download_destination.exists() {
              download_destination.set_file_name(format!("{suggested_filename} ({counter}){ext}"));
              counter += 1;
            }

            if download_started_handler(uri, &mut download_destination) {
              download.set_destination(&download_destination.to_string_lossy());
            } else {
              download.cancel();
            }
          }
        }
        // TODO: check if we may also need `false`
        true
      });

      download.connect_failed({
        let failed = failed.clone();
        move |_, _error| {
          *failed.borrow_mut() = true;
        }
      });

      if let Some(download_completed_handler) = download_completed_handler.clone() {
        download.connect_finished({
          let failed = failed.clone();
          move |download| {
            if let Some(uri) = download.request().and_then(|req| req.uri()) {
              let failed = *failed.borrow();
              let uri = uri.to_string();
              download_completed_handler(
                uri,
                (!failed)
                  .then(|| download.destination().map(PathBuf::from))
                  .flatten(),
                !failed,
              )
            }
          }
        });
      }
    });
  }
}

struct MainThreadRequest(URISchemeRequest);

impl MainThreadRequest {
  fn finish_with_response(&self, response: &URISchemeResponse) {
    self.0.finish_with_response(response);
  }
}

unsafe impl Send for MainThreadRequest {}
unsafe impl Sync for MainThreadRequest {}

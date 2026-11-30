// Adapted from tauri 2.12.5 scripts/ipc-protocol.js and process-ipc-message-fn.js.
// Copyright 2019-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0 OR MIT

;(function () {
  const invokeKey = __INVOKE_KEY__

  function encode(payload) {
    if (payload instanceof ArrayBuffer || ArrayBuffer.isView(payload) || Array.isArray(payload)) {
      return ['application/octet-stream', payload]
    }
    return ['application/json', JSON.stringify(payload, (_, value) => {
      if (value instanceof Map) return Object.fromEntries(value)
      if (value instanceof Uint8Array) return Array.from(value)
      if (value instanceof ArrayBuffer) return Array.from(new Uint8Array(value))
      if (value && typeof value === 'object' && '__TAURI_TO_IPC_KEY__' in value) {
        return value.__TAURI_TO_IPC_KEY__()
      }
      return value
    })]
  }

  async function send({ cmd, callback, error, payload, options }) {
    const ipc = window.__TAURI_INTERNALS__
    let id = error
    let result
    try {
      const [contentType, body] = encode(payload)
      const headers = new Headers(options && options.headers)
      headers.set('Content-Type', contentType)
      headers.set('Tauri-Callback', callback)
      headers.set('Tauri-Error', error)
      headers.set('Tauri-Invoke-Key', invokeKey)
      const response = await fetch(ipc.convertFileSrc(cmd, 'ipc'), {
        method: 'POST', headers, body
      })
      const type = (response.headers.get('Content-Type') || '').split(/[;,]/)[0].trim()
      if (type === 'application/json') result = await response.json()
      else if (type === 'text/plain') result = await response.text()
      else result = await response.arrayBuffer()
      if (response.ok && response.headers.get('Tauri-Response') === 'ok') id = callback
    } catch {
      result = {
        category: 'RESOURCE_UNAVAILABLE',
        code: 'ipc.transport_unavailable',
        message: 'The local desktop command channel is unavailable.'
      }
    }
    ipc.runCallback(id, result)
  }

  // Each invocation uses the bounded native protocol, including after errors.
  Object.defineProperty(window.__TAURI_INTERNALS__, 'postMessage', { value: send })
})()

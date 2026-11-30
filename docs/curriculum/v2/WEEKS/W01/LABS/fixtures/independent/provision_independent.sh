#!/bin/bash
# Provision the week 1 independent-lab state on CZ-TGT-01. Synthetic.
# Run as root inside the guest only:   bash provision_independent.sh <fixtures-root>
# It creates accounts, directories and service files, replaces the guest's sshd_config
# (the original is kept as /root/cz-sshd_config.orig) and starts the service.
# It refuses to run unless /etc/cz-lab-guest names CZ-TGT-01.
set -eu

FIX="${1:?usage: bash provision_independent.sh <fixtures-root>}"

if [ "$(id -u)" -ne 0 ]; then
  echo "refusing: run as root inside the guest" >&2
  exit 1
fi
if ! grep -qx 'CZ-TGT-01' /etc/cz-lab-guest 2>/dev/null; then
  echo "refusing: /etc/cz-lab-guest does not name CZ-TGT-01" >&2
  exit 1
fi
if ! command -v sshd >/dev/null 2>&1; then
  echo "refusing: no sshd in this guest; do not install it, use the paper variant" >&2
  exit 1
fi
for f in guided/cztoy_reportd.py independent/cztoy-audit.conf independent/cztoy-audit.service \
         independent/sudoers.d/40-ops independent/sshd_config independent/sshd_config.d/10-image.conf \
         independent/sshd_config.d/60-hardening.conf independent/spool/rec_0001.txt independent/spool/rec_0002.txt; do
  [ -f "$FIX/$f" ] || { echo "refusing: missing $FIX/$f" >&2; exit 1; }
done
visudo -cf "$FIX/independent/sudoers.d/40-ops"

groupadd --force auditors
groupadd --force ops
id svcaudit >/dev/null 2>&1 || useradd --system --user-group --no-create-home --shell /usr/sbin/nologin svcaudit
id labuser3 >/dev/null 2>&1 || useradd --create-home --shell /bin/bash --groups auditors labuser3
id labuser4 >/dev/null 2>&1 || useradd --create-home --shell /bin/bash --groups ops labuser4

install -d -m 0755 -o root -g root /opt/cztoy /etc/cztoy-audit /srv/cztoy-audit
install -m 0644 -o root -g root "$FIX/guided/cztoy_reportd.py" /opt/cztoy/cztoy_reportd.py
install -m 0644 -o root -g root "$FIX/independent/cztoy-audit.conf" /etc/cztoy-audit/cztoy.conf
install -m 0644 -o root -g root "$FIX/independent/cztoy-audit.service" /etc/systemd/system/cztoy-audit.service

install -d -m 0770 -o svcaudit -g ops /srv/cztoy-audit/spool
chmod 2770 /srv/cztoy-audit/spool
install -m 0660 -o svcaudit -g ops "$FIX/independent/spool/rec_0001.txt" /srv/cztoy-audit/spool/rec_0001.txt
install -m 0660 -o svcaudit -g ops "$FIX/independent/spool/rec_0002.txt" /srv/cztoy-audit/spool/rec_0002.txt
install -d -m 0750 -o svcaudit -g svcaudit /srv/cztoy-audit/scratch
install -d -m 0700 -o root -g root /srv/cztoy-audit/restricted
printf 'synthetic restricted marker\n' > /srv/cztoy-audit/restricted/intended_marker.txt
chmod 0600 /srv/cztoy-audit/restricted/intended_marker.txt

install -m 0440 -o root -g root "$FIX/independent/sudoers.d/40-ops" /etc/sudoers.d/40-ops

[ -f /root/cz-sshd_config.orig ] || cp -p /etc/ssh/sshd_config /root/cz-sshd_config.orig
install -d -m 0755 -o root -g root /etc/ssh/sshd_config.d
install -m 0644 -o root -g root "$FIX/independent/sshd_config" /etc/ssh/sshd_config
install -m 0644 -o root -g root "$FIX/independent/sshd_config.d/10-image.conf" /etc/ssh/sshd_config.d/10-image.conf
install -m 0644 -o root -g root "$FIX/independent/sshd_config.d/60-hardening.conf" /etc/ssh/sshd_config.d/60-hardening.conf
sshd -t
systemctl reload ssh.service || systemctl restart ssh.service

systemctl daemon-reload
systemctl enable --now cztoy-audit.service
printf 'independent state provisioned %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > /etc/cz-lab-state
echo "provisioned; record the time written in /etc/cz-lab-state"

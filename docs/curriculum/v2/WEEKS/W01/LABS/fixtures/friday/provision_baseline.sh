#!/bin/bash
# Provision the clean week 1 Friday baseline on CZ-TGT-01. Synthetic. It plants no fault.
# Run as root inside the guest only:   bash provision_baseline.sh <fixtures-root>
# Faults are applied afterwards by the preparer, from the instructor catalogue, and never by this file.
# It refuses to run unless /etc/cz-lab-guest names CZ-TGT-01.
set -eu

FIX="${1:?usage: bash provision_baseline.sh <fixtures-root>}"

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
for f in guided/cztoy_reportd.py friday/cztoy-spool.conf friday/cztoy-spool.service \
         friday/cztoy-spool.service.d/90-sandbox.conf friday/sshd_config.d/10-cz-lab.conf friday/outbox/batch_0001.txt; do
  [ -f "$FIX/$f" ] || { echo "refusing: missing $FIX/$f" >&2; exit 1; }
done

groupadd --force shippers
groupadd --force loaders
id svcspool >/dev/null 2>&1 || useradd --system --user-group --no-create-home --shell /usr/sbin/nologin svcspool
id labanalyst >/dev/null 2>&1 || useradd --create-home --shell /bin/bash labanalyst
id labuser6 >/dev/null 2>&1 || useradd --create-home --shell /bin/bash --groups shippers labuser6
id labuser7 >/dev/null 2>&1 || useradd --create-home --shell /bin/bash --groups loaders labuser7

install -d -m 0755 -o root -g root /opt/cztoy /etc/cztoy-spool /srv/cztoy-spool
install -m 0644 -o root -g root "$FIX/guided/cztoy_reportd.py" /opt/cztoy/cztoy_reportd.py
install -m 0644 -o root -g root "$FIX/friday/cztoy-spool.conf" /etc/cztoy-spool/cztoy.conf
install -m 0644 -o root -g root "$FIX/friday/cztoy-spool.service" /etc/systemd/system/cztoy-spool.service
install -d -m 0755 -o root -g root /etc/systemd/system/cztoy-spool.service.d
install -m 0644 -o root -g root "$FIX/friday/cztoy-spool.service.d/90-sandbox.conf" /etc/systemd/system/cztoy-spool.service.d/90-sandbox.conf

install -d -m 0750 -o svcspool -g shippers /srv/cztoy-spool/outbox
chmod 2750 /srv/cztoy-spool/outbox
install -m 0640 -o svcspool -g shippers "$FIX/friday/outbox/batch_0001.txt" /srv/cztoy-spool/outbox/batch_0001.txt
install -d -m 0730 -o svcspool -g loaders /srv/cztoy-spool/inbox
chmod 2730 /srv/cztoy-spool/inbox
install -d -m 0750 -o svcspool -g svcspool /srv/cztoy-spool/scratch

install -d -m 0755 -o root -g root /etc/ssh/sshd_config.d
install -m 0644 -o root -g root "$FIX/friday/sshd_config.d/10-cz-lab.conf" /etc/ssh/sshd_config.d/10-cz-lab.conf
sshd -t
systemctl reload ssh.service || systemctl restart ssh.service

systemctl daemon-reload
systemctl enable --now cztoy-spool.service
printf 'friday baseline provisioned %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > /etc/cz-lab-state
echo "baseline provisioned; record the time written in /etc/cz-lab-state"

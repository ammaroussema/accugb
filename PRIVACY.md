# Privacy Policy

AccuGB is a free, open-source Game Boy/Game Boy Color emulator licensed under the GNU General Public License v3.0.

## 1. Data Collected by AccuGB Developers

* **Telemetry & Analytics:** AccuGB does **not** collect telemetry, usage analytics, or crash reports.
* **Developer-Operated Servers:** AccuGB operates **no** developer-owned backend servers or data warehouses.
* **Data Retention:** Because no user data is collected or transmitted to developer-operated servers, **data retention by the AccuGB developers is 0 days (none)**.

## 2. Local Data Stored on Your Device

AccuGB stores configuration and gameplay files locally on your device alongside the executable or in your configured directories:

* `accugb.cfg` — Emulator settings (directories, input bindings, hotkeys, boot mode, video/audio options, link IP/port, camera source and camera image path).
* `.recent_roms` — Recently opened ROM file paths (last 10).
* Save files (`.sav`), internal save states and BESS save state files.
* Screenshots and Game Boy Printer images, saved to your configured screenshots directory when you capture/print.
* An optional `accugb_profile.log` written by the built-in debug profiler when you use it.

You can delete any of this data at any time by removing the files above (settings and recents are recreated with defaults on next launch).

## 3. Third-Party Network Services

AccuGB only uses the network in the following user-facing case:

1. **Link Play (`TCP/IP`)**
   * **Server Location:** None — connections go directly between your machine and the IP address/port you enter (host or join). Nothing passes through AccuGB developer servers.
   * **Data Sent:** Only the serial link bytes exchanged with the peer you connect to, and only while a link session is active.
   * **Retention & Policy:** Governed by your own network setup and the peer you choose to play with.

No other network requests are made. In particular:

* **Update checks:** The "Check for Updates" dialog is currently a local placeholder and performs **no network request**; no personal data or identifiers are transmitted anywhere.
* **Webcam / camera capture:** Frames from your webcam (or the image file you pick) are processed locally and fed only into the emulated Pocket Camera cartridge. They are never uploaded or shared.
* There is no account system, no RetroAchievements integration, and no crash reporting.

## 4. GDPR Compliance

AccuGB does not collect, process, or retain personal data on any developer-controlled servers. Everything listed in section 2 lives strictly on your device and can be deleted at any time by removing the files or clearing your settings. The only data that ever leaves your machine is serial link traffic to a peer you explicitly connect to, and only while that session is active.

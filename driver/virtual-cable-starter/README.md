# WAM Virtual Cable Driver Starter Kit (WDK / SysVAD)

This folder is a **template** for building your own custom-named 4-channel Windows virtual audio cable driver (`WAM Cable 1` – `WAM Cable 4`) based on Microsoft's official **SysVAD** WaveRT sample.

> **Important:** Windows 10/11 blocks unsigned kernel-mode drivers by default. This folder intentionally does **not** ship a prebuilt `.sys` binary or bypass Windows security. To use your own compiled driver publicly without Test Signing Mode, you must sign it via **Microsoft Partner Center (EV certificate / WHQL)** or an open-source signing sponsor such as **SignPath Foundation**.

## Recommended Ready-Made Alternatives (No Driver Build Needed)
- **Soundweave** — 4 free signed virtual cables: https://soundweave.net/
- **SteelSeries Sonar** — 5+ free signed virtual channels: https://steelseries.com/gg/sonar
- **VB-Cable** — 1 free cable (+ A+B / C+D packs): https://vb-audio.com/Cable/
- **Virtual-Audio-Driver (MIT, SignPath-signed)** — https://github.com/VirtualDrivers/Virtual-Audio-Driver

## Prerequisites to Build Your Own Driver
1. **Visual Studio 2022** with the **Desktop development with C++** workload.
2. **Windows Driver Kit (WDK)** matching your Windows SDK version.
3. Microsoft's **SysVAD** sample:
   `https://github.com/microsoft/Windows-driver-samples/tree/main/audio/sysvad`

## Steps
1. Copy the `audio/sysvad` sample into a local build folder and duplicate the speaker/mic subdevice pair 4 times (or use `WAMVirtualCable.inf` as your naming/device-ID reference for `WAM Cable 1` through `WAM Cable 4`).
2. Build the `x64 Release` driver in Visual Studio to produce `WAMVirtualCable.sys` and `WAMVirtualCable.cat`.
3. Copy `WAMVirtualCable.sys`, `WAMVirtualCable.cat`, and your customized `WAMVirtualCable.inf` into this folder.
4. For local testing only, run PowerShell **as Administrator**:
   ```powershell
   .\install-test-driver.ps1
   ```
5. Reboot if prompted, open **Windows Audio Mixer → Settings → Virtual Cables**, and click **↻ Refresh Devices** — `WAM Cable 1`–`4` will be detected automatically and auto-linked whenever you press **`+` on BUSES**.

## Uninstall Test Driver
Run PowerShell **as Administrator**:
```powershell
.\uninstall-test-driver.ps1
```

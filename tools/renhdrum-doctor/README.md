# renhdrum-doctor

Small Windows tool that writes `renhdrum-doctor-report.txt` for bug reports.

- Loads `renhdrum.dll` from the exe's folder (full path), checks the ABI, then calls `renhdrum_report_write`.
- Appends the searched folder (with user-identifying parts redacted), whether `renhdrum.ini` is present next to the exe,
  and what SDL3 sees: controller `VID:PID`, USB / Bluetooth, the SDL driver used for Xbox controllers
  (GUID byte 14: `x` XInput, `g` GameInput, `w` WGI, `r` RawInput), trigger-rumble capability
  (`SDL_PROP_GAMEPAD_CAP_TRIGGER_RUMBLE_BOOLEAN`), and whether a 4-channel audio endpoint (DualSense) exists.
- Never writes a user name, machine name, serial number, device path or personal path. Check the file before you attach it.

Build (needs MSYS2 UCRT64 gcc + SDL3, same as Lab Bench):

```powershell
powershell -ExecutionPolicy Bypass -File tools\renhdrum-doctor\build.ps1
```

Run `tools\renhdrum-doctor\out\renhdrum-doctor.exe` with your controller connected, then paste the report into the issue form.
If detailed rumble or HD Haptics does not run, close **DS4Windows** and disable **Steam Input** (or quit Steam) before testing.
The Lab Bench `R` report also includes the same core section.

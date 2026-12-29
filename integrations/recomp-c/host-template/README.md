# host-template

A ~70-line host layer for the RenHDrum recomp bridge: three callbacks (`hos_log`, `hos_now_ns`, `hos_sdl_init`) plus
nine wrappers (`start`, `attach`, `detach`, `vibration`, `vibration_for`, `claims`, `permit`, `shutdown`,
`trigger_external`).

- Off by default: `host_rh_start(0)` loads nothing; with the option on and no DLL it logs the reason and stays off.
- `host_rh_start(1)` keeps any saved `enable_hd_rumble=0` setting from `renhdrum.ini` instead of forcing it back on.
- Copy `host_renhdrum.{c,h}` into your host next to the untouched bridge, replace the three callbacks, wire the nine calls.
- Read [`docs/integration/checklist.md`](../../../docs/integration/checklist.md) before shipping.
- `test_host_template.c` needs no controller. Build and run (MSVC):

```cmd
cl /nologo /W4 /WX /I include /I integrations\recomp-c\bridge /I integrations\recomp-c\host-template ^
  integrations\recomp-c\host-template\test_host_template.c integrations\recomp-c\host-template\host_renhdrum.c ^
  integrations\recomp-c\bridge\renhdrum_recomp_bridge.c /Fe:host_template_test.exe
```

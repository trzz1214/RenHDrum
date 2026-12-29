/* test_host_template.c - runs without a controller: checks the default-off path and an
   attach / vibration / detach / off / on cycle when RenHDrum is off or missing. Exit 0 = OK. */
#include <stdio.h>
#include "host_renhdrum.h"

int main(void) {
    if (host_rh_start(0) != 0) return 1;          /* option off: nothing loads */
    if (host_rh_vibration(0, 0.5f, 160.f, 0.5f, 320.f) != 0) return 2;
    if (host_rh_vibration_for(NULL, 0, 0.5f, 160.f, 0.5f, 320.f) != 0) return 3;
    if (host_rh_detach(NULL) != 0) return 4;
    if (host_rh_claims(NULL) != 0) return 5;
    host_rh_attach(NULL);
    host_rh_permit(1);
    host_rh_trigger_external(0, 1);
    host_rh_shutdown();

    /* Start -> attach -> vibrate -> detach -> shutdown -> restart cycle (may or may not find a DLL). */
    (void)host_rh_start(1);
    host_rh_attach(NULL);
    (void)host_rh_vibration_for(NULL, 0, 0.4f, 160.f, 0.4f, 320.f);
    (void)host_rh_detach(NULL);
    host_rh_shutdown();
    if (host_rh_start(0) != 0) return 6;
    if (host_rh_vibration_for(NULL, 0, 0.4f, 160.f, 0.4f, 320.f) != 0) return 7;
    if (host_rh_detach(NULL) != 0) return 8;
    (void)host_rh_start(1);
    host_rh_attach(NULL);
    (void)host_rh_detach(NULL);
    host_rh_shutdown();
    puts("host-template test: OK");
    return 0;
}

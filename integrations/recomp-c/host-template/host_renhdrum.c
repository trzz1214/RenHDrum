/* host_renhdrum.c - see host_renhdrum.h. Windows only (the bridge is). */
#include "host_renhdrum.h"

#include <stdarg.h>
#include <stdio.h>
#include <windows.h>

#include "renhdrum.h"
#include "renhdrum_recomp_bridge.h"

/* ---- The three callbacks the bridge needs from the host: replace with your engine's. ---- */
void hos_log(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    fputc('\n', stderr);
    va_end(ap);
}

int64_t hos_now_ns(void) {
    LARGE_INTEGER f, c;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&c);
    return (int64_t)((double)c.QuadPart * 1e9 / (double)f.QuadPart);
}

int hos_sdl_init(uint32_t subsystems) {
    /* Call SDL_InitSubSystem(subsystems) here; 0 = failed, non-zero = ok. Keep that one successful init and return 1 on
       later calls without calling SDL again: SDL counts these calls in 8 bits, and the 256th one restarts SDL audio,
       which silences the game. */
    (void)subsystems;
    return 1;
}

/* ---- The nine wrappers. ---- */
static int g_on;

int host_rh_start(int user_enabled) {
    if (!user_enabled) {
        hos_log("renhdrum: off (option disabled)");
        return 0;
    }
    if (!rh_load()) {
        hos_log("renhdrum: off (%s)", rh_status_line());
        return 0;
    }
    g_on = 1;
    return 1;
}

void host_rh_attach(void *pad) { if (g_on) rh_attach(pad); }
int host_rh_detach(void *pad) { return g_on ? rh_detach(pad) : 0; }
int host_rh_vibration(int side, float al, float fl, float ah, float fh) {
    return g_on ? rh_vibration(side, al, fl, ah, fh) : 0;
}
int host_rh_vibration_for(void *pad, int side, float al, float fl, float ah, float fh) {
    return g_on ? rh_vibration_for(pad, side, al, fl, ah, fh) : 0;
}
int host_rh_claims(void *pad) { return g_on ? rh_pad_is_claimed(pad) : 0; }
void host_rh_permit(int on) { if (g_on) rh_permit(on); }
void host_rh_trigger_external(int side, int on) { if (g_on) rh_trigger_external(side, on); }
void host_rh_shutdown(void) {
    if (!g_on) return;
    g_on = 0;
    rh_shutdown();
}

/* host_renhdrum.h - thin host layer for the RenHDrum bridge (template, ~65 lines of logic).
   Copy this folder into your host, keep renhdrum_recomp_bridge.{c,h} untouched, and replace the three
   callbacks in host_renhdrum.c (hos_log, hos_now_ns, hos_sdl_init) with your engine's own.
   Off by default: nothing is loaded until the user turns the option on. */
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Nine wrappers the game calls. Every one is a no-op when RenHDrum is off or missing. */
int  host_rh_start(int user_enabled);   /* 1 = loaded and usable; 0 = off (reason is logged) */
void host_rh_attach(void *sdl_gamepad); /* after SDL_OpenGamepad */
int  host_rh_detach(void *sdl_gamepad); /* before SDL_CloseGamepad; 1 = detached a claimed pad */
int  host_rh_vibration(int side, float al, float fl, float ah, float fh); /* 1 = RenHDrum drives the pad */
int  host_rh_vibration_for(void *sdl_gamepad, int side, float al, float fl, float ah, float fh); /* per-pad rumble */
int  host_rh_claims(void *sdl_gamepad); /* 1 = RenHDrum owns this pad: skip the game's own rumble */
void host_rh_permit(int on);            /* 0 while paused / in menus, 1 in gameplay */
void host_rh_shutdown(void);            /* call on EVERY exit path before ExitProcess */
void host_rh_trigger_external(int side, int on); /* 1 = the game drives that adaptive trigger itself */

#ifdef __cplusplus
}
#endif

/* rh_surface.h - when a footstep or a shield slide should be felt, and as which effect.
   Pure rules: no controller, no allocation, no clock, no dependency on the bridge. The game reports what happens, the
   rules answer with an RhSurfaceCue, and the game passes that to rh_fx_play / rh_fx_loop. All calls from one thread.
   Footsteps tell the player that the ground changed; the slide tells them the shield touched down and on what. */
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum RhGround {
    RH_GROUND_NONE = 0, /* unknown or in the air: always silent */
    RH_GROUND_GRASS, RH_GROUND_SAND, RH_GROUND_WATER, RH_GROUND_METAL, RH_GROUND_WOOD,
    RH_GROUND_ICE, RH_GROUND_SNOW, RH_GROUND_MUD, RH_GROUND_STONE,
    RH_GROUND_COUNT
} RhGround;

/* One row of a game's own table: every ground name starting with `prefix` is `ground`. The longest match wins. */
typedef struct RhGroundName { const char *prefix; RhGround ground; } RhGroundName;

typedef struct RhSurfaceOptions {
    int steps_on;      /* 0 = off (default), 1 = only when the ground changes */
    int step_strength; /* 0..100, one setting for every game, default 100 */
    int slide_on;      /* shield slide, default 1 */
} RhSurfaceOptions;
#define RH_SURFACE_OPTIONS_DEFAULT { 0, 100, 1 }

/* Zero-initialise. */
typedef struct RhSurfaceState {
    int loud_seen; uint32_t loud_ms;
    int cand, cand_steps, felt, left_to_play, next_side;
    int step_seen; uint32_t step_ms;
    int burst_seen; uint32_t burst_ms;
    int slide_ground; uint32_t slide_ms, grain_ms; int slide_air, sliding, loop_on;
} RhSurfaceState;

typedef struct RhSurfaceCue {
    int play;         /* 1 = rh_fx_play(kind, strength, pan) */
    uint32_t kind;    /* RENHDRUM_FX_STEP_* */
    float strength, pan;
    int set_loop;     /* 1 = rh_fx_loop(RENHDRUM_FX_LOOP_ICE_SLIDE, loop_level, 0) */
    float loop_level;
} RhSurfaceCue;

RhGround rh_ground_from_name(const char *name, const RhGroundName *table, int rows);

/* Every frame, before the two calls below, with rh_game_rumble_amp(). */
void rh_surface_game_rumble(RhSurfaceState *st, float amp, uint32_t now_ms);

/* One footstep. foot: -1 left, 1 right, 0 unknown (sides alternate). busy: fighting, menu, cutscene.
   Returns cue->play. */
int rh_surface_step(RhSurfaceState *st, const RhSurfaceOptions *opt, RhGround ground, int foot, int running,
                    int busy, uint32_t now_ms, RhSurfaceCue *cue);

/* Every frame. sliding: riding the shield. contact: 1 = shield on the ground, 0 = in the air, -1 = the game cannot tell
   (a soft generic glide is used and `ground` is ignored). Returns 1 when the cue holds something to send. */
int rh_surface_slide(RhSurfaceState *st, const RhSurfaceOptions *opt, int sliding, int contact, RhGround ground,
                     uint32_t now_ms, RhSurfaceCue *cue);

#ifdef __cplusplus
}
#endif

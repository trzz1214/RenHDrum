/* rh_surface.c - see rh_surface.h. */
#include "rh_surface.h"
#include "renhdrum.h"
#include <string.h>

#define STEP_WALK 0.08f       /* peak vibration of one step */
#define STEP_RUN 0.12f        /* also the ceiling */
#define STEP_GAP_MS 250u
#define STEP_CONFIRM 2        /* steps in a row before a new ground counts */
#define STEP_PLAYS 2          /* steps felt after that */
#define BURST_REST_MS 2000u   /* between two ground changes, so a patchwork floor does not buzz */
#define GAME_LOUD 0.12f
#define GAME_LOUD_MS 100u
#define SLIDE_PEAK 0.15f
#define SLIDE_CLEAR_MS 3000u
#define SLIDE_FADE_MS 2000u
#define SLIDE_GRAIN_MS 150u
#define GLIDE_LEVEL 0.15f

/* Peak amplitude of each RENHDRUM_FX_STEP_* at strength 1, so every ground is equally strong in the hand. */
static const struct { uint32_t kind; float peak; } k_ground[RH_GROUND_COUNT] = {
    {0, 0.0f},
    {RENHDRUM_FX_STEP_GRASS, 0.35f}, {RENHDRUM_FX_STEP_SAND, 0.40f},  {RENHDRUM_FX_STEP_WATER, 0.45f},
    {RENHDRUM_FX_STEP_METAL, 0.55f}, {RENHDRUM_FX_STEP_WOOD, 0.60f},  {RENHDRUM_FX_STEP_ICE, 0.40f},
    {RENHDRUM_FX_STEP_SNOW, 0.50f},  {RENHDRUM_FX_STEP_MUD, 0.55f},   {RENHDRUM_FX_STEP_STONE, 0.50f},
};

static int known(int ground) { return ground > RH_GROUND_NONE && ground < RH_GROUND_COUNT; }

static int game_is_loud(const RhSurfaceState *st, uint32_t now_ms) {
    return st->loud_seen && now_ms - st->loud_ms <= GAME_LOUD_MS;
}

static void cue_ground(RhSurfaceCue *cue, int ground, float peak, float pan) {
    cue->play = 1;
    cue->kind = k_ground[ground].kind;
    cue->strength = peak / k_ground[ground].peak;
    cue->pan = pan;
}

RhGround rh_ground_from_name(const char *name, const RhGroundName *table, int rows) {
    RhGround best = RH_GROUND_NONE;
    size_t best_len = 0;
    if (!name || !table) return best;
    for (int i = 0; i < rows; i++) {
        size_t n = table[i].prefix ? strlen(table[i].prefix) : 0;
        if (n > best_len && strncmp(name, table[i].prefix, n) == 0) {
            best = table[i].ground;
            best_len = n;
        }
    }
    return best;
}

void rh_surface_game_rumble(RhSurfaceState *st, float amp, uint32_t now_ms) {
    if (amp > GAME_LOUD) {
        st->loud_seen = 1;
        st->loud_ms = now_ms;
    } else if (!game_is_loud(st, now_ms)) {
        st->loud_seen = 0; /* forget it before the 32-bit clock can wrap back onto it */
    }
}

int rh_surface_step(RhSurfaceState *st, const RhSurfaceOptions *opt, RhGround ground, int foot, int running,
                    int busy, uint32_t now_ms, RhSurfaceCue *cue) {
    memset(cue, 0, sizeof *cue);
    int side = foot < 0 ? -1 : foot > 0 ? 1 : (st->next_side ? st->next_side : -1);
    st->next_side = -side;
    if (!opt->steps_on || !known(ground)) {
        st->cand = RH_GROUND_NONE;
        st->cand_steps = 0;
        st->left_to_play = 0;
        if (!opt->steps_on) st->felt = RH_GROUND_NONE;
        return 0;
    }
    if ((int)ground != st->cand) {
        st->cand = ground;
        st->cand_steps = 0;
        st->left_to_play = 0;
    }
    if (st->cand_steps < STEP_CONFIRM) st->cand_steps++;
    if (st->cand_steps >= STEP_CONFIRM && st->felt != st->cand) {
        st->felt = st->cand;
        if (!st->burst_seen || now_ms - st->burst_ms >= BURST_REST_MS) {
            st->left_to_play = STEP_PLAYS;
            st->burst_seen = 1;
            st->burst_ms = now_ms;
        }
    }
    if (st->left_to_play <= 0) return 0;
    st->left_to_play--; /* a swallowed step is spent, never made up for later */
    if (busy || game_is_loud(st, now_ms) || (st->step_seen && now_ms - st->step_ms < STEP_GAP_MS)) return 0;
    int pct = opt->step_strength < 0 ? 0 : opt->step_strength > 100 ? 100 : opt->step_strength;
    if (pct == 0) return 0;
    st->step_seen = 1;
    st->step_ms = now_ms;
    cue_ground(cue, ground, (running ? STEP_RUN : STEP_WALK) * (float)pct / 100.0f, (float)side);
    return 1;
}

/* 1 for the first SLIDE_CLEAR_MS, then down to 0. */
static float slide_level(uint32_t age_ms) {
    if (age_ms <= SLIDE_CLEAR_MS) return 1.0f;
    age_ms -= SLIDE_CLEAR_MS;
    return age_ms >= SLIDE_FADE_MS ? 0.0f : 1.0f - (float)age_ms / (float)SLIDE_FADE_MS;
}

static int loop_cue(RhSurfaceState *st, RhSurfaceCue *cue, float level) {
    if (level <= 0.0f && !st->loop_on) return 0;
    st->loop_on = level > 0.0f;
    cue->set_loop = 1;
    cue->loop_level = level;
    return 1;
}

int rh_surface_slide(RhSurfaceState *st, const RhSurfaceOptions *opt, int sliding, int contact, RhGround ground,
                     uint32_t now_ms, RhSurfaceCue *cue) {
    memset(cue, 0, sizeof *cue);
    if (!opt->slide_on || !sliding) {
        st->sliding = 0;
        return loop_cue(st, cue, 0.0f);
    }
    int fresh = !st->sliding;
    st->sliding = 1;
    if (contact < 0) {
        if (fresh) st->slide_ms = now_ms;
        uint32_t age = now_ms - st->slide_ms;
        if (age > SLIDE_CLEAR_MS + SLIDE_FADE_MS) st->slide_ms = now_ms - (SLIDE_CLEAR_MS + SLIDE_FADE_MS) - 1u;
        return loop_cue(st, cue, game_is_loud(st, now_ms) ? 0.0f : GLIDE_LEVEL * slide_level(age));
    }
    int stopped = loop_cue(st, cue, 0.0f); /* contact became known while the generic glide was on */
    if (fresh) st->slide_ground = RH_GROUND_NONE;
    if (!contact) {
        st->slide_air = 1;
        return stopped;
    }
    if (!known(ground)) return stopped;
    if (fresh || st->slide_air || (int)ground != st->slide_ground) {
        st->slide_ms = now_ms;
        st->grain_ms = now_ms - SLIDE_GRAIN_MS;
        st->slide_ground = ground;
        st->slide_air = 0;
    }
    uint32_t age = now_ms - st->slide_ms;
    float level = slide_level(age);
    if (level <= 0.0f) {
        st->slide_ms = now_ms - (SLIDE_CLEAR_MS + SLIDE_FADE_MS); /* stay silent however long the slide lasts */
        return stopped;
    }
    if (now_ms - st->grain_ms < SLIDE_GRAIN_MS || game_is_loud(st, now_ms)) return stopped;
    st->grain_ms = now_ms;
    cue_ground(cue, ground, SLIDE_PEAK * level, 0.0f);
    return 1;
}

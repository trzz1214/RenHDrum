/* test_rh_surface.c - footstep and shield-slide rules, no controller needed. */
#include "rh_surface.h"
#include "renhdrum.h"
#include <stdio.h>
#include <string.h>

static int bad;
#define CHECK(x) do { if (!(x)) { printf("FAIL line %d: %s\n", __LINE__, #x); bad++; } } while (0)
#define NEAR(a, b) ((a) - (b) < 0.0005f && (b) - (a) < 0.0005f)

static const float peak[RH_GROUND_COUNT] = {0, 0.35f, 0.40f, 0.45f, 0.55f, 0.60f, 0.40f, 0.50f, 0.55f, 0.50f};
static const RhSurfaceOptions on = {1, 100, 1};
static RhSurfaceCue c;

static int step(RhSurfaceState *s, RhGround g, uint32_t t) { return rh_surface_step(s, &on, g, 0, 0, 0, t, &c); }

static void names(void) {
    static const RhGroundName t[] = {{"Mt_Grass", RH_GROUND_GRASS}, {"Mt_GrassWithMud", RH_GROUND_MUD}, {"Mt_Wood", RH_GROUND_WOOD}};
    CHECK(rh_ground_from_name("Mt_Grass_03", t, 3) == RH_GROUND_GRASS);
    CHECK(rh_ground_from_name("Mt_GrassWithMud", t, 3) == RH_GROUND_MUD);
    CHECK(rh_ground_from_name("Mt_Lava", t, 3) == RH_GROUND_NONE);
    CHECK(rh_ground_from_name("", t, 3) == RH_GROUND_NONE && rh_ground_from_name(NULL, t, 3) == RH_GROUND_NONE);
}

static void every_ground(void) {
    const RhSurfaceOptions def = RH_SURFACE_OPTIONS_DEFAULT;
    CHECK(def.steps_on == 0 && def.step_strength == 100 && def.slide_on == 1);
    for (int g = RH_GROUND_GRASS; g < RH_GROUND_COUNT; g++) {
        RhSurfaceState s; memset(&s, 0, sizeof s);
        int n = 0;
        for (int i = 0; i < 12; i++) {
            int r = step(&s, (RhGround)g, 1000u + 400u * (uint32_t)i);
            CHECK(r == (i == 1 || i == 2)); /* the first step only confirms, then exactly two are felt */
            if (r) { n++; CHECK(c.kind == RENHDRUM_FX_STEP_GRASS + (uint32_t)(g - 1)); CHECK(NEAR(c.strength * peak[g], 0.08f)); }
        }
        CHECK(n == 2);
        memset(&s, 0, sizeof s);
        for (int i = 0; i < 2; i++) rh_surface_step(&s, &on, (RhGround)g, 1, 1, 0, 1000u + 400u * (uint32_t)i, &c);
        CHECK(c.play && NEAR(c.strength * peak[g], 0.12f) && c.pan == 1.0f);
        memset(&s, 0, sizeof s);
        for (int i = 0; i < 12; i++) CHECK(!rh_surface_step(&s, &def, (RhGround)g, 0, 1, 0, 1000u + 400u * (uint32_t)i, &c) && !c.play && !c.set_loop);
    }
    RhSurfaceState s; memset(&s, 0, sizeof s);
    for (int i = 0; i < 9; i++) CHECK(!step(&s, RH_GROUND_NONE, 1000u + 400u * (uint32_t)i));
    CHECK(!step(&s, (RhGround)99, 9000) && !step(&s, (RhGround)99, 9400));
}

static void step_rules(void) {
    RhSurfaceState s; memset(&s, 0, sizeof s);
    int n = 0;
    for (int i = 0; i < 100; i++) n += step(&s, (i & 1) ? RH_GROUND_WOOD : RH_GROUND_STONE, 1000u + 400u * (uint32_t)i);
    CHECK(n == 0); /* never two steps on one ground */
    memset(&s, 0, sizeof s);
    uint32_t last = 0; n = 0;
    for (int i = 0; i < 200; i++) { /* two steps each, 60 s: at most one pair per 2 s */
        uint32_t t = 1000u + 300u * (uint32_t)i;
        if (step(&s, (i & 2) ? RH_GROUND_WOOD : RH_GROUND_STONE, t)) { CHECK(!last || t - last >= 250u); last = t; n++; }
    }
    CHECK(n > 0 && n <= 60);
    memset(&s, 0, sizeof s); n = 0;
    for (int i = 0; i < 30; i++) if (step(&s, RH_GROUND_WOOD, 1000u + 100u * (uint32_t)i)) n++;
    CHECK(n == 1); /* 100 ms apart: the second one is dropped, not delayed */
    memset(&s, 0, sizeof s); step(&s, RH_GROUND_WOOD, 1000); step(&s, RH_GROUND_WOOD, 1400);
    float a = c.pan; step(&s, RH_GROUND_WOOD, 1800);
    CHECK(a * c.pan == -1.0f); /* unknown foot: sides alternate */
    memset(&s, 0, sizeof s);
    for (int i = 0; i < 8; i++) CHECK(!rh_surface_step(&s, &on, RH_GROUND_WOOD, 0, 0, i < 4, 1000u + 400u * (uint32_t)i, &c)); /* fight over: nothing made up */
    RhSurfaceOptions half = {1, 50, 1}, zero = {1, 0, 1}, big = {1, 900, 1};
    memset(&s, 0, sizeof s); for (int i = 0; i < 2; i++) rh_surface_step(&s, &half, RH_GROUND_WOOD, 0, 1, 0, 1000u + 400u * (uint32_t)i, &c);
    CHECK(c.play && NEAR(c.strength * 0.60f, 0.06f));
    memset(&s, 0, sizeof s); for (int i = 0; i < 4; i++) CHECK(!rh_surface_step(&s, &zero, RH_GROUND_WOOD, 0, 1, 0, 1000u + 400u * (uint32_t)i, &c));
    memset(&s, 0, sizeof s); for (int i = 0; i < 2; i++) rh_surface_step(&s, &big, RH_GROUND_WOOD, 0, 1, 0, 1000u + 400u * (uint32_t)i, &c);
    CHECK(c.play && NEAR(c.strength * 0.60f, 0.12f));
}

static void game_wins(void) {
    static const struct { float amp; uint32_t ago; int want; } k[] = {{0.13f, 0, 0}, {0.13f, 100, 0}, {0.13f, 101, 1}, {0.12f, 0, 1}};
    for (int i = 0; i < 4; i++) {
        RhSurfaceState s; memset(&s, 0, sizeof s);
        step(&s, RH_GROUND_WOOD, 1000);
        rh_surface_game_rumble(&s, k[i].amp, 2000 - k[i].ago);
        rh_surface_game_rumble(&s, 0.0f, 2000);
        CHECK(step(&s, RH_GROUND_WOOD, 2000) == k[i].want);
    }
    RhSurfaceState s; memset(&s, 0, sizeof s);
    for (uint32_t t = 1000; t < 3000; t += 16) { rh_surface_game_rumble(&s, 0.5f, t); CHECK(!rh_surface_slide(&s, &on, 1, 1, RH_GROUND_SNOW, t, &c)); }
}

static void slide(void) {
    RhSurfaceState s; memset(&s, 0, sizeof s);
    int early = 0, late = 0, again = 0, air = 0, change = 0; float first = 0, prev = 1;
    for (uint32_t t = 0; t < 20000; t += 16) {
        int contact = !(t >= 12000 && t < 13000);
        RhGround g = t < 16000 ? RH_GROUND_GRASS : RH_GROUND_STONE;
        if (!rh_surface_slide(&s, &on, 1, contact, g, 5000 + t, &c)) continue;
        CHECK(c.play && !c.set_loop && c.pan == 0.0f);
        float p = c.strength * (g == RH_GROUND_GRASS ? 0.35f : 0.50f);
        CHECK(p <= 0.1505f && c.kind == (g == RH_GROUND_GRASS ? RENHDRUM_FX_STEP_GRASS : RENHDRUM_FX_STEP_STONE));
        if (t < 3000) { early++; first = p; CHECK(NEAR(p, 0.15f)); }
        else if (t < 5000) { CHECK(p <= prev); }
        else if (t < 12000) late++;
        else if (t < 13000) air++;
        else if (t < 16000) again++;
        else change++;
        prev = p;
    }
    CHECK(early >= 15 && NEAR(first, 0.15f) && late == 0 && air == 0 && again >= 15 && change >= 15);
    memset(&s, 0, sizeof s); int n = 0;
    for (uint32_t t = 0; t < 4000; t += 16) n += rh_surface_slide(&s, &on, 1, 1, RH_GROUND_NONE, t, &c);
    CHECK(n == 0);
    RhSurfaceOptions off = {1, 100, 0}; memset(&s, 0, sizeof s);
    for (uint32_t t = 0; t < 4000; t += 16) n += rh_surface_slide(&s, &off, 1, 1, RH_GROUND_GRASS, t, &c) + rh_surface_slide(&s, &off, 1, -1, RH_GROUND_GRASS, t, &c);
    CHECK(n == 0);
}

static void glide(void) {
    RhSurfaceState s; memset(&s, 0, sizeof s);
    float level = -1; int calls_late = 0;
    for (uint32_t t = 0; t < 9000; t += 16) {
        if (rh_surface_slide(&s, &on, 1, -1, RH_GROUND_NONE, 700 + t, &c)) { CHECK(c.set_loop && !c.play); level = c.loop_level; if (t > 5100) calls_late++; }
        if (t < 3000) CHECK(level >= 0.10f && level <= 0.15f);
    }
    CHECK(level == 0.0f && calls_late == 0);
    rh_surface_slide(&s, &on, 0, -1, RH_GROUND_NONE, 9800, &c);
    CHECK(rh_surface_slide(&s, &on, 1, -1, RH_GROUND_NONE, 9900, &c) && c.loop_level > 0.10f);
    CHECK(rh_surface_slide(&s, &on, 0, -1, RH_GROUND_NONE, 9916, &c) && c.set_loop && c.loop_level == 0.0f); /* leaving stops it once */
    CHECK(!rh_surface_slide(&s, &on, 0, -1, RH_GROUND_NONE, 9932, &c));
}

int main(void) {
    names(); every_ground(); step_rules(); game_wins(); slide(); glide();
    printf(bad ? "test_rh_surface: %d failed\n" : "test_rh_surface: OK\n", bad);
    return bad != 0;
}

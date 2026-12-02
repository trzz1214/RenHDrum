/* Switch Pro Controller 1 (057E:2009) frequency response sweep tool.
   Plan 170 step 3d: measures raw hardware frequency response without Switch 2
   curve, crisp_notes, or x1.2 boost. Works over USB or Bluetooth via SDL3 HID.

   Schedule (~83.0 s total, 81 steps):
     - Marker: 1000 ms @ 160 Hz (low band), amp 0.50 + 2000 ms silence
     - For amp in {0.25, 0.50}:
         - Low band:  20 log-spaced steps from 40 Hz to 320 Hz (600 ms on + 400 ms off)
         - High band: 20 log-spaced steps from 80 Hz to 1250 Hz (600 ms on + 400 ms off)
   Writes schedule and actual timestamps to pro_quet_tan.csv next to the executable. */
#include <ctype.h>
#include <math.h>
#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#endif

#include <SDL3/SDL.h>

#include "renhdrum.h"

#define NINTENDO_VID 0x057E
#define PRO_CONTROLLER_PID 0x2009

#define STEPS_PER_BAND 20
#define TOTAL_STEPS (1 + 2 * 2 * STEPS_PER_BAND) /* 81 */

#define MARKER_FREQ_HZ 160.0
#define MARKER_AMP 0.50f
#define MARKER_ON_MS 1000ULL
#define MARKER_OFF_MS 2000ULL

#define STEP_ON_MS 600ULL
#define STEP_OFF_MS 400ULL

#define SEND_PERIOD_NS 15000000ULL /* ~15 ms */
#define STOP_BURST_COUNT 3

typedef enum BandKind {
    BAND_LOW = 0,
    BAND_HIGH = 1
} BandKind;

typedef struct SweepStep {
    int index;
    const char *kind; /* "marker" | "sweep" */
    BandKind band;
    double freq_hz;
    float amp;
    uint64_t on_ms;
    uint64_t off_ms;
    uint64_t t_start_ms;
    uint64_t t_end_ms;
} SweepStep;

static volatile sig_atomic_t g_stop = 0;
static uint8_t g_pkt_counter = 0;
static uint64_t g_writes_ok = 0;
static uint64_t g_writes_fail = 0;

static void on_sigint(int sig) {
    (void)sig;
    g_stop = 1;
}

#ifdef _WIN32
static BOOL WINAPI on_console_ctrl(DWORD ctrl_type) {
    switch (ctrl_type) {
    case CTRL_C_EVENT:
    case CTRL_BREAK_EVENT:
    case CTRL_CLOSE_EVENT:
        g_stop = 1;
        return TRUE;
    default:
        return FALSE;
    }
}
#endif

static bool contains_bth_ci(const char *s) {
    if (!s) {
        return false;
    }
    for (const char *p = s; p[0] && p[1] && p[2]; ++p) {
        if (tolower((unsigned char)p[0]) == 'b' &&
            tolower((unsigned char)p[1]) == 't' &&
            tolower((unsigned char)p[2]) == 'h') {
            return true;
        }
    }
    return false;
}

static bool detect_is_usb(const SDL_hid_device_info *d) {
    if (d->bus_type == SDL_HID_API_BUS_USB) {
        return true;
    }
    if (d->bus_type == SDL_HID_API_BUS_BLUETOOTH) {
        return false;
    }
    if (contains_bth_ci(d->path) || d->interface_number < 0) {
        return false;
    }
    return true;
}

static void build_neutral_packet(uint8_t out10[10]) {
    out10[0] = 0x10;
    out10[1] = g_pkt_counter++ & 0x0F;
    out10[2] = 0x00;
    out10[3] = 0x01;
    out10[4] = 0x40;
    out10[5] = 0x40;
    out10[6] = 0x00;
    out10[7] = 0x01;
    out10[8] = 0x40;
    out10[9] = 0x40;
}

static void build_step_packet(const SweepStep *s, uint8_t out10[10]) {
    uint8_t encoded8[8];
    const float freq = (float)s->freq_hz;
    int32_t rc;
    if (s->band == BAND_LOW) {
        rc = renhdrum_encode_standard_packet(
            freq, s->amp, 320.0f, 0.0f,
            freq, s->amp, 320.0f, 0.0f,
            encoded8);
    } else {
        rc = renhdrum_encode_standard_packet(
            160.0f, 0.0f, freq, s->amp,
            160.0f, 0.0f, freq, s->amp,
            encoded8);
    }
    if (rc != RENHDRUM_OK) {
        build_neutral_packet(out10);
        return;
    }
    out10[0] = 0x10;
    out10[1] = g_pkt_counter++ & 0x0F;
    memcpy(&out10[2], encoded8, 8);
}

static bool write_hid_packet(SDL_hid_device *dev, const uint8_t *buf, size_t len) {
    int n = SDL_hid_write(dev, buf, len);
    if (n < 0) {
        g_writes_fail++;
        return false;
    }
    g_writes_ok++;
    return true;
}

static void send_stop_burst(SDL_hid_device *dev) {
    uint8_t pkt[10];
    for (int i = 0; i < STOP_BURST_COUNT; ++i) {
        build_neutral_packet(pkt);
        write_hid_packet(dev, pkt, sizeof(pkt));
        if (i + 1 < STOP_BURST_COUNT) {
            SDL_Delay(15);
        }
    }
}

static int drain_input(SDL_hid_device *dev, int wait_ms) {
    uint8_t rx[64];
    int count = 0;
    for (int i = 0; i < 8; ++i) {
        int n = SDL_hid_read_timeout(dev, rx, sizeof(rx), i == 0 ? wait_ms : 5);
        if (n <= 0) {
            break;
        }
        count++;
    }
    return count;
}

static void usb_handshake(SDL_hid_device *dev) {
    const uint8_t cmds[4] = {0x02, 0x03, 0x02, 0x04};
    const char *names[4] = {"handshake 0x02", "baud 3Mbps 0x03", "handshake2 0x02", "ForceUSB 0x04"};
    for (int i = 0; i < 4; ++i) {
        uint8_t pkt[2] = {0x80, cmds[i]};
        int wn = SDL_hid_write(dev, pkt, sizeof(pkt));
        int rn = drain_input(dev, 100);
        printf("USB %s: write=%d, replies=%d\n", names[i], wn, rn);
        SDL_Delay(20);
    }
}

static bool send_enable_rumble(SDL_hid_device *dev) {
    uint8_t buf[49];
    uint8_t rx[64];
    bool got_ack = false;

    for (int attempt = 0; attempt < 3 && !got_ack; ++attempt) {
        memset(buf, 0, sizeof(buf));
        buf[0] = 0x01;
        buf[1] = g_pkt_counter++ & 0x0F;
        buf[2] = 0x00;
        buf[3] = 0x01;
        buf[4] = 0x40;
        buf[5] = 0x40;
        buf[6] = 0x00;
        buf[7] = 0x01;
        buf[8] = 0x40;
        buf[9] = 0x40;
        buf[10] = 0x48; /* Subcommand: Enable vibration */
        buf[11] = 0x01; /* Enable */

        int wn = SDL_hid_write(dev, buf, sizeof(buf));
        if (wn < 0) {
            printf("Subcommand 0x48 0x01 attempt %d write failed: %s\n", attempt + 1, SDL_GetError());
            SDL_Delay(30);
            continue;
        }

        const uint64_t deadline = SDL_GetTicksNS() + 150ULL * 1000000ULL;
        while (SDL_GetTicksNS() < deadline) {
            int rn = SDL_hid_read_timeout(dev, rx, sizeof(rx), 25);
            if (rn <= 0) {
                continue;
            }
            if (rn >= 15 && rx[0] == 0x21 && rx[14] == 0x48) {
                got_ack = true;
                printf("Subcommand 0x48 0x01 ACK received (status=0x%02X).\n", rx[13]);
                break;
            }
        }
    }

    if (!got_ack) {
        printf("Warning: no 0x21 ACK observed for subcommand 0x48 0x01; continuing anyway.\n");
    }
    return got_ack;
}

static uint64_t build_schedule(SweepStep steps[TOTAL_STEPS]) {
    const float amps[2] = {0.25f, 0.50f};
    uint64_t cursor_ms = 0;
    int idx = 0;

    /* Step 0: 1 s marker @ 160 Hz, amp 0.50 + 2 s silence */
    steps[idx].index = idx;
    steps[idx].kind = "marker";
    steps[idx].band = BAND_LOW;
    steps[idx].freq_hz = MARKER_FREQ_HZ;
    steps[idx].amp = MARKER_AMP;
    steps[idx].on_ms = MARKER_ON_MS;
    steps[idx].off_ms = MARKER_OFF_MS;
    steps[idx].t_start_ms = cursor_ms;
    steps[idx].t_end_ms = cursor_ms + MARKER_ON_MS;
    cursor_ms += MARKER_ON_MS + MARKER_OFF_MS;
    idx++;

    for (int a = 0; a < 2; ++a) {
        const float amp = amps[a];
        for (int i = 0; i < STEPS_PER_BAND; ++i) {
            const double t = (double)i / (double)(STEPS_PER_BAND - 1);
            const double f = 40.0 * pow(320.0 / 40.0, t);
            steps[idx].index = idx;
            steps[idx].kind = "sweep";
            steps[idx].band = BAND_LOW;
            steps[idx].freq_hz = f;
            steps[idx].amp = amp;
            steps[idx].on_ms = STEP_ON_MS;
            steps[idx].off_ms = STEP_OFF_MS;
            steps[idx].t_start_ms = cursor_ms;
            steps[idx].t_end_ms = cursor_ms + STEP_ON_MS;
            cursor_ms += STEP_ON_MS + STEP_OFF_MS;
            idx++;
        }
        for (int i = 0; i < STEPS_PER_BAND; ++i) {
            const double t = (double)i / (double)(STEPS_PER_BAND - 1);
            const double f = 80.0 * pow(1250.0 / 80.0, t);
            steps[idx].index = idx;
            steps[idx].kind = "sweep";
            steps[idx].band = BAND_HIGH;
            steps[idx].freq_hz = f;
            steps[idx].amp = amp;
            steps[idx].on_ms = STEP_ON_MS;
            steps[idx].off_ms = STEP_OFF_MS;
            steps[idx].t_start_ms = cursor_ms;
            steps[idx].t_end_ms = cursor_ms + STEP_ON_MS;
            cursor_ms += STEP_ON_MS + STEP_OFF_MS;
            idx++;
        }
    }
    return cursor_ms;
}

static void print_schedule_summary(const SweepStep steps[TOTAL_STEPS], uint64_t total_ms) {
    printf("Schedule: %d steps, total duration %.3f s\n", TOTAL_STEPS, (double)total_ms / 1000.0);
    for (int i = 0; i < TOTAL_STEPS; ++i) {
        const SweepStep *s = &steps[i];
        uint8_t pkt[10];
        build_step_packet(s, pkt);
        printf("  %2d %-6s %-4s %7.2f Hz  amp=%.2f  [%.3f .. %.3f s]  %02X%02X%02X%02X\n",
               s->index, s->kind, s->band == BAND_LOW ? "low" : "high", s->freq_hz, s->amp,
               (double)s->t_start_ms / 1000.0, (double)s->t_end_ms / 1000.0,
               pkt[2], pkt[3], pkt[4], pkt[5]);
    }
}

static void format_csv_path(char *out, size_t cap) {
    const char *base = SDL_GetBasePath();
    if (base && base[0] != '\0') {
        snprintf(out, cap, "%spro_quet_tan.csv", base);
    } else {
        snprintf(out, cap, "pro_quet_tan.csv");
    }
}

static void wait_until_ns(uint64_t target_ns) {
    while (!g_stop) {
        uint64_t now = SDL_GetTicksNS();
        if (now >= target_ns) {
            break;
        }
        uint64_t rem = target_ns - now;
        if (rem > 2000000ULL) {
            SDL_Delay(1);
        } else {
            SDL_DelayPrecise(250000);
        }
    }
}

int main(int argc, char **argv) {
#ifdef _WIN32
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCtrlHandler(on_console_ctrl, TRUE);
#endif
    signal(SIGINT, on_sigint);

    SweepStep steps[TOTAL_STEPS];
    const uint64_t total_ms = build_schedule(steps);

    if (argc > 1 && strcmp(argv[1], "--print-schedule") == 0) {
        print_schedule_summary(steps, total_ms);
        return 0;
    }

    if (!SDL_Init(0)) {
        fprintf(stderr, "SDL_Init failed: %s\n", SDL_GetError());
        return 1;
    }
    SDL_hid_init();

    SDL_hid_device_info *list = SDL_hid_enumerate(NINTENDO_VID, PRO_CONTROLLER_PID);
    SDL_hid_device *dev = NULL;
    bool is_usb = true;
    char chosen_path[512];
    chosen_path[0] = '\0';

    /* Pass 1: prefer standard Gamepad usage (0x0001 / 0x0005), fallback to any openable handle. */
    for (int pass = 0; pass < 2 && !dev; ++pass) {
        for (SDL_hid_device_info *d = list; d; d = d->next) {
            const bool is_gamepad_usage = (d->usage_page == 0x0001 && d->usage == 0x0005);
            if (pass == 0 && !is_gamepad_usage) {
                continue;
            }
            SDL_hid_device *cand = SDL_hid_open_path(d->path);
            if (cand) {
                dev = cand;
                is_usb = detect_is_usb(d);
                snprintf(chosen_path, sizeof(chosen_path), "%s", d->path ? d->path : "(unknown)");
                printf("Opened Switch Pro 1 (%s): usage_page=0x%04X usage=0x%04X iface=%d bus=%d path=%s\n",
                       is_usb ? "USB" : "Bluetooth",
                       d->usage_page, d->usage, d->interface_number, (int)d->bus_type, chosen_path);
                break;
            }
        }
    }

    if (!dev) {
        fprintf(stderr,
                "No Switch Pro Controller 1 (057E:2009) found. "
                "Plug it in over USB or pair it over Bluetooth, and close apps that hold the controller.\n");
        SDL_hid_free_enumeration(list);
        SDL_hid_exit();
        SDL_Quit();
        return 1;
    }

    char csv_path[1024];
    format_csv_path(csv_path, sizeof(csv_path));
    FILE *csv = fopen(csv_path, "w");
    if (!csv) {
        fprintf(stderr, "Error: cannot open CSV output '%s'\n", csv_path);
        SDL_hid_close(dev);
        SDL_hid_free_enumeration(list);
        SDL_hid_exit();
        SDL_Quit();
        return 1;
    }
    fprintf(csv, "index,kind,t_start_s,t_end_s,t_actual_start_s,t_actual_end_s,band,freq_hz,amp,pkt_hex\n");
    fflush(csv);

    if (is_usb) {
        usb_handshake(dev);
    }
    send_enable_rumble(dev);
    send_stop_burst(dev);
    SDL_Delay(100);

    printf("Starting sweep: %d steps (%.1f s total). CSV: %s\n",
           TOTAL_STEPS, (double)total_ms / 1000.0, csv_path);
    printf("Press Ctrl+C to stop cleanly.\n");
    fflush(stdout);

    const uint64_t t0_ns = SDL_GetTicksNS();
    for (int i = 0; i < TOTAL_STEPS && !g_stop; ++i) {
        const SweepStep *s = &steps[i];
        const uint64_t step_start_target_ns = t0_ns + s->t_start_ms * 1000000ULL;
        const uint64_t step_end_target_ns = t0_ns + s->t_end_ms * 1000000ULL;
        const uint64_t cycle_end_target_ns = t0_ns + (s->t_end_ms + s->off_ms) * 1000000ULL;

        wait_until_ns(step_start_target_ns);
        if (g_stop) {
            break;
        }

        uint8_t pkt[10];
        build_step_packet(s, pkt);
        const uint64_t actual_start_ns = SDL_GetTicksNS();
        uint64_t next_send_ns = actual_start_ns;

        printf("[%2d/%d] %-6s %-4s %7.2f Hz  amp=%.2f\n",
               i + 1, TOTAL_STEPS, s->kind, s->band == BAND_LOW ? "low" : "high",
               s->freq_hz, s->amp);
        fflush(stdout);

        while (!g_stop && SDL_GetTicksNS() < step_end_target_ns) {
            pkt[1] = g_pkt_counter++ & 0x0F;
            write_hid_packet(dev, pkt, sizeof(pkt));
            next_send_ns += SEND_PERIOD_NS;
            const uint64_t wait_target =
                next_send_ns < step_end_target_ns ? next_send_ns : step_end_target_ns;
            wait_until_ns(wait_target);
        }

        const uint64_t actual_end_ns = SDL_GetTicksNS();
        send_stop_burst(dev);

        fprintf(csv, "%d,%s,%.3f,%.3f,%.4f,%.4f,%s,%.3f,%.2f,"
                "%02X%02X%02X%02X%02X%02X%02X%02X%02X%02X\n",
                s->index, s->kind,
                (double)s->t_start_ms / 1000.0,
                (double)s->t_end_ms / 1000.0,
                (double)(actual_start_ns - t0_ns) / 1e9,
                (double)(actual_end_ns - t0_ns) / 1e9,
                s->band == BAND_LOW ? "low" : "high",
                s->freq_hz,
                s->amp,
                pkt[0], pkt[1], pkt[2], pkt[3], pkt[4],
                pkt[5], pkt[6], pkt[7], pkt[8], pkt[9]);
        fflush(csv);

        if (!g_stop) {
            wait_until_ns(cycle_end_target_ns);
        }
    }

    send_stop_burst(dev);
    fclose(csv);
    SDL_hid_close(dev);
    SDL_hid_free_enumeration(list);
    SDL_hid_exit();
    SDL_Quit();

    printf("%s. HID writes ok=%llu fail=%llu. CSV: %s\n",
           g_stop ? "Stopped early by Ctrl+C (silent packet sent)" : "Frequency sweep complete",
           (unsigned long long)g_writes_ok,
           (unsigned long long)g_writes_fail,
           csv_path);
    return g_stop ? 130 : 0;
}

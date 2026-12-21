/* Flydigi Apex 5 on Windows: finds the pad, plays the core's test vibration on the grips, then (with the argument
   "triggers") walks through the adaptive trigger presets while you pull L2 / R2, or (with "full") ramps the grips
   to full motor power.

   cl /W4 /I..\..\include flydigi_apex5.c /link /LIBPATH:..\..\target\release renhdrum.dll.lib hid.lib setupapi.lib */
#include <windows.h>
#include <setupapi.h>
#include <hidsdi.h>
#include <stdio.h>
#include <string.h>
#include "renhdrum.h"

static HANDLE pad = INVALID_HANDLE_VALUE;
static volatile LONG stop;

static BOOL WINAPI on_ctrl(DWORD type) {
    (void)type;
    InterlockedExchange(&stop, 1);
    return TRUE; /* main() stops the motors and frees the triggers */
}

/* One overlapped transfer. Returns the byte count, 0 on timeout or error. */
static DWORD transfer(int write, uint8_t *buf, DWORD ms) {
    OVERLAPPED o;
    DWORD n = 0;
    memset(&o, 0, sizeof o);
    o.hEvent = CreateEventW(NULL, TRUE, FALSE, NULL);
    if (!o.hEvent) return 0;
    BOOL ok = write ? WriteFile(pad, buf, RENHDRUM_FLYDIGI_REPORT_SIZE, NULL, &o)
                    : ReadFile(pad, buf, RENHDRUM_FLYDIGI_REPORT_SIZE, NULL, &o);
    if (ok || GetLastError() == ERROR_IO_PENDING) {
        if (WaitForSingleObject(o.hEvent, ms) != WAIT_OBJECT_0) CancelIoEx(pad, &o);
        if (!GetOverlappedResult(pad, &o, &n, TRUE)) n = 0;
    }
    CloseHandle(o.hEvent);
    return n;
}

static int is_apex5(void) {
    uint8_t r[RENHDRUM_FLYDIGI_REPORT_SIZE];
    renhdrum_flydigi_info_request(r);
    if (!transfer(1, r, 200)) return 0;
    for (int i = 0; i < 50; i++) {
        DWORD n = transfer(0, r, 20);
        int32_t answer = n ? renhdrum_flydigi_is_apex5(r, n) : 0;
        if (answer) return answer == 1;
    }
    return 0;
}

/* The command interface is the collection with usage page 0xFFA0 and 32-byte reports. */
static int open_pad(void) {
    GUID guid;
    HidD_GetHidGuid(&guid);
    HDEVINFO set = SetupDiGetClassDevsW(&guid, NULL, NULL, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
    if (set == INVALID_HANDLE_VALUE) return 0;
    SP_DEVICE_INTERFACE_DATA itf;
    itf.cbSize = sizeof itf;
    for (DWORD i = 0; pad == INVALID_HANDLE_VALUE && SetupDiEnumDeviceInterfaces(set, NULL, &guid, i, &itf); i++) {
        union { SP_DEVICE_INTERFACE_DETAIL_DATA_W d; uint8_t bytes[2048]; } u;
        u.d.cbSize = sizeof u.d;
        if (!SetupDiGetDeviceInterfaceDetailW(set, &itf, &u.d, sizeof u, NULL, NULL)) continue;
        if (!wcsstr(u.d.DevicePath, L"vid_37d7&pid_2501")) continue;
        pad = CreateFileW(u.d.DevicePath, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                          OPEN_EXISTING, FILE_FLAG_OVERLAPPED, NULL);
        if (pad == INVALID_HANDLE_VALUE) continue;
        PHIDP_PREPARSED_DATA pre;
        HIDP_CAPS caps;
        int ok = 0;
        if (HidD_GetPreparsedData(pad, &pre)) {
            ok = HidP_GetCaps(pre, &caps) == HIDP_STATUS_SUCCESS && caps.UsagePage == 0xFFA0 &&
                 caps.OutputReportByteLength == RENHDRUM_FLYDIGI_REPORT_SIZE;
            HidD_FreePreparsedData(pre);
        }
        if (!ok || !is_apex5()) {
            CloseHandle(pad);
            pad = INVALID_HANDLE_VALUE;
        }
    }
    SetupDiDestroyDeviceInfoList(set);
    return pad != INVALID_HANDLE_VALUE;
}

static int send_motors(const uint16_t *motors4) {
    uint8_t r[RENHDRUM_FLYDIGI_REPORT_SIZE];
    return renhdrum_flydigi_rumble_report(motors4, r) == RENHDRUM_OK && transfer(1, r, 100) != 0;
}

static int send_trigger(int side, const uint8_t *effect11_or_null) {
    uint8_t r[RENHDRUM_FLYDIGI_REPORT_SIZE];
    return renhdrum_flydigi_trigger_report(side, effect11_or_null, r) == RENHDRUM_OK && transfer(1, r, 100) != 0;
}

static void play_grips(void) {
    RenHdcXboxRumble *x = renhdrum_xbox_rumble_create_motors(true, 2); /* true: 20 ms pacing */
    int sent = 0, failed = 0;
    ULONGLONG start = GetTickCount64();
    if (!x) return;
    for (;;) {
        RenHdSideSample l, r;
        uint16_t motors[4];
        uint32_t t = (uint32_t)(GetTickCount64() - start);
        if (stop || renhdrum_demo_sample(RENHDRUM_DEMO_CHECKUP, t, &l, &r) != 1) break;
        int64_t us = (int64_t)t * 1000;
        renhdrum_xbox_rumble_push_half_sample(x, us, false, l.amp_low, l.freq_low, l.amp_high, l.freq_high);
        renhdrum_xbox_rumble_push_half_sample(x, us, true, r.amp_low, r.freq_low, r.amp_high, r.freq_high);
        if (renhdrum_xbox_rumble_tick(x, us, motors) == 1) {
            for (int i = 0; i < 2; i++) {
                uint32_t v = (uint32_t)motors[i] * RENHDRUM_FLYDIGI_GRIP_GAIN;
                motors[i] = (uint16_t)(v > 65535 ? 65535 : v);
            }
            if (send_motors(motors)) sent++;
            else failed++, renhdrum_xbox_rumble_resend(x);
        }
        Sleep(5);
    }
    renhdrum_xbox_rumble_destroy(x);
    printf("grips: %d reports sent, %d failed\n", sent, failed);
}

/* Raw motor power, past the mapper: left, right, then both grips. */
static void play_full(void) {
    static const char *const names[] = {"left grip", "right grip", "both grips"};
    static const int percent[] = {10, 25, 50, 100};
    for (int g = 0; g < 3; g++) {
        for (int i = 0; i < 4; i++) {
            const uint16_t level = (uint16_t)(65535 * percent[i] / 100);
            const uint16_t motors[4] = {g != 1 ? level : 0, g != 0 ? level : 0, 0, 0};
            const uint16_t silent[4] = {0, 0, 0, 0};
            if (stop) return;
            printf("%s %d %%\n", names[g], percent[i]);
            fflush(stdout);
            /* Repeated: the 2.4 GHz receiver can lose a report. */
            for (int t = 0; !stop && t < 1000; t += 100) {
                if (!send_motors(motors)) printf("grip write failed\n");
                Sleep(100);
            }
            for (int t = 0; t < 400; t += 100) {
                send_motors(silent);
                Sleep(100);
            }
        }
    }
}

static void play_triggers(void) {
    static const struct { uint8_t id; const char *what; } steps[] = {
        {RENHDRUM_TRIG_HEAVY_LOAD, "heavy: firm resistance almost from the start"},
        {RENHDRUM_TRIG_TENSION, "bow: resistance after a short free pull"},
        {RENHDRUM_TRIG_TWO_STAGE, "two-stage: a wall that breaks through deeper in"},
        {RENHDRUM_TRIG_AUTO_FIRE, "auto fire: slow pulses while pulled"},
        {RENHDRUM_TRIG_WHEELSPIN, "wheelspin: fast vibration while pulled"},
    };
    RenHdcTriggerPreset *p = renhdrum_trigger_preset_create();
    if (!p) return;
    for (size_t i = 0; !stop && i < sizeof steps / sizeof *steps; i++) {
        printf("pull L2 / R2 now, %s\n", steps[i].what);
        fflush(stdout);
        ULONGLONG end = GetTickCount64() + 4500;
        while (!stop && GetTickCount64() < end) {
            uint8_t effect[11];
            uint32_t now = (uint32_t)GetTickCount64();
            renhdrum_trigger_preset_set(p, steps[i].id, 1.0f, now);
            if (renhdrum_trigger_preset_tick(p, now, effect) == 1) {
                if (!send_trigger(0, effect) || !send_trigger(1, effect)) printf("trigger write failed\n");
            }
            Sleep(5);
        }
    }
    renhdrum_trigger_preset_destroy(p);
}

int main(int argc, char **argv) {
    static const uint16_t silent[4] = {0, 0, 0, 0};
    if (!RENHDRUM_ABI_COMPATIBLE(renhdrum_version())) return 2;
    if (!open_pad()) {
        fprintf(stderr, "No Flydigi Apex 5 found (cable or 2.4 GHz receiver).\n");
        return 1;
    }
    printf("Flydigi Apex 5 found\n");
    SetConsoleCtrlHandler(on_ctrl, TRUE);
    if (argc > 1 && strcmp(argv[1], "full") == 0) {
        play_full();
    } else {
        play_grips();
        if (argc > 1 && strcmp(argv[1], "triggers") == 0) play_triggers();
    }
    /* Trigger effects stay in the pad, so always free both sides. */
    int ok = 0;
    for (int i = 0; i < 3; i++) { /* the 2.4 GHz receiver can lose a report */
        ok |= send_motors(silent) & send_trigger(0, NULL) & send_trigger(1, NULL);
        Sleep(20);
    }
    printf(ok ? "stopped, triggers free\n" : "stop failed\n");
    CloseHandle(pad);
    return ok ? 0 : 1;
}

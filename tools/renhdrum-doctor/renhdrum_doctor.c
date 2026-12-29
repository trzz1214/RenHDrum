/* renhdrum-doctor: writes a privacy-safe report for bug reports.
   Loads renhdrum.dll next to the exe (full path, LoadLibraryExW), checks the ABI, writes the core
   report (renhdrum_report_write), then appends what SDL3 sees: controller VID:PID, USB/Bluetooth,
   SDL driver, trigger-rumble capability and 4-channel audio endpoints. No user name, machine name,
   serial number or device path is written. */
#include <windows.h>
#include <ctype.h>
#include <stdio.h>
#include <string.h>
#include <SDL3/SDL.h>
#include "renhdrum.h"

typedef int32_t (*check_abi_fn)(uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
typedef int32_t (*report_fn)(const char *);
typedef uint32_t (*version_fn)(void);

static const char *conn_text(SDL_JoystickConnectionState s) {
    switch (s) {
    case SDL_JOYSTICK_CONNECTION_WIRED: return "USB";
    case SDL_JOYSTICK_CONNECTION_WIRELESS: return "Bluetooth/wireless";
    default: return "unknown";
    }
}

static const char *xbox_driver_name(Uint8 sig) {
    switch (sig) {
    case 'x': return "XInput";
    case 'g': return "GameInput";
    case 'w': return "WGI";
    case 'r': return "RawInput";
    default:  return "other";
    }
}

static int strncase_match(const char *s, const char *needle, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (tolower((unsigned char)s[i]) != tolower((unsigned char)needle[i])) return 0;
    }
    return 1;
}

static void replace_ci_in_place(char *buf, size_t cap, const char *needle, const char *repl) {
    size_t nlen = strlen(needle);
    size_t rlen = strlen(repl);
    if (nlen == 0) return;
    char tmp[MAX_PATH * 3];
    size_t si = 0, di = 0, slen = strlen(buf);
    while (si < slen && di + 1 < sizeof(tmp)) {
        if (si + nlen <= slen && strncase_match(buf + si, needle, nlen)) {
            if (di + rlen + 1 >= sizeof(tmp)) break;
            memcpy(tmp + di, repl, rlen);
            di += rlen;
            si += nlen;
        } else {
            tmp[di++] = buf[si++];
        }
    }
    tmp[di] = '\0';
    snprintf(buf, cap, "%s", tmp);
}

static void redact_profile_segments(char *buf, size_t cap) {
    const char *markers[3] = { "\\users\\", "/users/", "/home/" };
    for (int m = 0; m < 3; m++) {
        const char *mk = markers[m];
        size_t mlen = strlen(mk);
        for (;;) {
            size_t len = strlen(buf);
            size_t pos = len;
            for (size_t i = 0; i + mlen <= len; i++) {
                if (strncase_match(buf + i, mk, mlen)) {
                    pos = i;
                    break;
                }
            }
            if (pos == len) break;
            size_t start = pos;
            if (m == 0 && pos >= 2 && buf[pos - 1] == ':') start = pos - 2;
            size_t after = pos + mlen;
            size_t end = after;
            while (end < len && buf[end] != '\\' && buf[end] != '/') end++;
            if (end == after) break;
            char tmp[MAX_PATH * 3];
            snprintf(tmp, sizeof(tmp), "%.*s<profile>%s", (int)start, buf, buf + end);
            snprintf(buf, cap, "%s", tmp);
        }
    }
}

static void redact_dir_utf8(const wchar_t *wdir, char *out, size_t out_cap) {
    int n = WideCharToMultiByte(CP_UTF8, 0, wdir, -1, out, (int)out_cap, NULL, NULL);
    if (n <= 0) {
        snprintf(out, out_cap, "<unknown>");
        return;
    }
    struct { const char *var; const char *repl; size_t min_len; } rules[] = {
        { "APPDATA",      "<config>",   1 },
        { "LOCALAPPDATA", "<local>",    1 },
        { "USERPROFILE",  "<profile>",  1 },
        { "HOME",         "<profile>",  1 },
        { "COMPUTERNAME", "<host>",     4 },
        { "USERNAME",     "<redacted>", 4 },
        { "USER",         "<redacted>", 4 },
    };
    char vals[7][MAX_PATH * 3];
    size_t lens[7];
    size_t order[7];
    for (int i = 0; i < 7; i++) {
        order[i] = (size_t)i;
        vals[i][0] = '\0';
        lens[i] = 0;
        const char *v = getenv(rules[i].var);
        if (v && strlen(v) >= rules[i].min_len) {
            snprintf(vals[i], sizeof(vals[i]), "%s", v);
            lens[i] = strlen(vals[i]);
        }
    }
    for (int i = 0; i < 7; i++) {
        for (int j = i + 1; j < 7; j++) {
            if (lens[order[j]] > lens[order[i]]) {
                size_t t = order[i];
                order[i] = order[j];
                order[j] = t;
            }
        }
    }
    for (int i = 0; i < 7; i++) {
        size_t k = order[i];
        if (lens[k] > 0) replace_ci_in_place(out, out_cap, vals[k], rules[k].repl);
    }
    redact_profile_segments(out, out_cap);
    replace_ci_in_place(out, out_cap, "\\appdata\\", "\\<config-data>\\");
    replace_ci_in_place(out, out_cap, "/appdata/", "/<config-data>/");
}

static void write_exe_dir_info(FILE *f, const wchar_t *dir) {
    char redacted[MAX_PATH * 3];
    redact_dir_utf8(dir, redacted, sizeof(redacted));
    wchar_t ini[MAX_PATH];
    _snwprintf(ini, MAX_PATH, L"%srenhdrum.ini", dir);
    ini[MAX_PATH - 1] = L'\0';
    DWORD attr = GetFileAttributesW(ini);
    int ini_present = (attr != INVALID_FILE_ATTRIBUTES && !(attr & FILE_ATTRIBUTE_DIRECTORY));
    fprintf(f, "flag_files_dir: %s\n", redacted);
    fprintf(f, "renhdrum.ini: %s\n", ini_present ? "present" : "absent");
}

static int count_audio(int *four_ch) {
    int n = 0;
    SDL_AudioDeviceID *dev = SDL_GetAudioPlaybackDevices(&n);
    *four_ch = 0;
    for (int i = 0; dev && i < n; i++) {
        SDL_AudioSpec spec;
        if (SDL_GetAudioDeviceFormat(dev[i], &spec, NULL) && spec.channels == 4) (*four_ch)++;
    }
    SDL_free(dev);
    return n;
}

static void append_sdl(FILE *f) {
    int n = 0, wired_ds5 = 0;
    fprintf(f, "\nsdl_version: %d.%d.%d\n", SDL_VERSIONNUM_MAJOR(SDL_GetVersion()),
            SDL_VERSIONNUM_MINOR(SDL_GetVersion()), SDL_VERSIONNUM_MICRO(SDL_GetVersion()));
    fprintf(f, "sdl_hid_driver_hint: %s\n", SDL_GetHint(SDL_HINT_JOYSTICK_HIDAPI) ? "set" : "unset");
    if (!SDL_Init(SDL_INIT_GAMEPAD | SDL_INIT_AUDIO)) {
        fprintf(f, "sdl_init: failed\n");
        return;
    }
    SDL_JoystickID *ids = SDL_GetGamepads(&n);
    fprintf(f, "gamepads: %d\n", n);
    for (int i = 0; ids && i < n; i++) {
        SDL_Gamepad *pad = SDL_OpenGamepad(ids[i]);
        if (!pad) {
            fprintf(f, "  #%d: open failed\n", i);
            continue;
        }
        SDL_PropertiesID p = SDL_GetGamepadProperties(pad);
        Uint16 vid = SDL_GetGamepadVendor(pad);
        Uint16 pid = SDL_GetGamepadProduct(pad);
        SDL_GamepadType gtype = SDL_GetGamepadType(pad);
        if (vid == 0x054C && (pid == 0x0CE6 || pid == 0x0DF2) &&
            SDL_GetGamepadConnectionState(pad) == SDL_JOYSTICK_CONNECTION_WIRED) wired_ds5 = 1;
        const char *gname = SDL_GetGamepadName(pad);
        fprintf(f, "  #%d: %04X:%04X %s, link=%s\n", i, vid,
                pid, gname ? gname : "unknown",
                conn_text(SDL_GetGamepadConnectionState(pad)));
        fprintf(f, "      sdl_type=%d trigger_rumble=%s rumble=%s\n", (int)gtype,
                SDL_GetBooleanProperty(p, SDL_PROP_GAMEPAD_CAP_TRIGGER_RUMBLE_BOOLEAN, false) ? "yes" : "no",
                SDL_GetBooleanProperty(p, SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN, false) ? "yes" : "no");
        if (vid == 0x045E || gtype == SDL_GAMEPAD_TYPE_XBOX360 || gtype == SDL_GAMEPAD_TYPE_XBOXONE) {
            SDL_GUID guid = SDL_GetGamepadGUIDForID(ids[i]);
            Uint8 sig = guid.data[14];
            if (sig >= 32 && sig <= 126) {
                fprintf(f, "      xbox_sdl_driver=%s (guid[14]='%c')\n", xbox_driver_name(sig), (char)sig);
            } else {
                fprintf(f, "      xbox_sdl_driver=%s (guid[14]=0x%02X)\n", xbox_driver_name(sig), (unsigned)sig);
            }
        }
        SDL_CloseGamepad(pad);
    }
    SDL_free(ids);

    {
        const char *ad = SDL_GetCurrentAudioDriver();
        fprintf(f, "sdl_audio_driver: %s\n", ad ? ad : "none");
        fprintf(f, "sdl_video_driver: %s\n", SDL_GetCurrentVideoDriver() ? SDL_GetCurrentVideoDriver() : "none");
    }
    /* Windows enables the DualSense audio endpoint a moment after the pad is plugged in: wait up to 3 s. */
    int four_ch = 0, waited_ms = 0;
    int adev_n = count_audio(&four_ch);
    while (wired_ds5 && four_ch == 0 && waited_ms < 3000) {
        SDL_Delay(200);
        waited_ms += 200;
        adev_n = count_audio(&four_ch);
    }
    fprintf(f, "audio_playback_devices: %d\n", adev_n);
    fprintf(f, "audio_4ch_devices: %d (DualSense speaker/haptics endpoint is 4-channel)\n", four_ch);
    if (waited_ms) fprintf(f, "audio_4ch_wait_ms: %d\n", waited_ms);
    SDL_Quit();
}

int main(void) {
    wchar_t dir[MAX_PATH], dll[MAX_PATH];
    DWORD len = GetModuleFileNameW(NULL, dir, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) return 2;
    wchar_t *slash = wcsrchr(dir, L'\\');
    if (!slash) return 2;
    slash[1] = L'\0';
    _snwprintf(dll, MAX_PATH, L"%srenhdrum.dll", dir);
    dll[MAX_PATH - 1] = L'\0';

    char out_path[MAX_PATH];
    snprintf(out_path, sizeof(out_path), "renhdrum-doctor-report.txt");

    HMODULE h = LoadLibraryExW(dll, NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
    FILE *f = NULL;
    if (!h) {
        f = fopen(out_path, "wb");
        if (f) {
            fprintf(f, "RenHDrum doctor\nrenhdrum.dll: not found next to the exe\n");
            write_exe_dir_info(f, dir);
            fclose(f);
        }
        printf("renhdrum.dll not found next to renhdrum-doctor.exe. Wrote %s\n", out_path);
        return 1;
    }
    check_abi_fn check = (check_abi_fn)(void *)GetProcAddress(h, "renhdrum_check_abi");
    report_fn report = (report_fn)(void *)GetProcAddress(h, "renhdrum_report_write");
    int32_t abi = check ? check(RENHDRUM_VERSION, (uint32_t)sizeof(RenHdcConfig), (uint32_t)sizeof(RenHdcSettings),
                                (uint32_t)sizeof(RenHdcOption), (uint32_t)sizeof(RenHdcDeviceInfo))
                        : -100;
    if (abi != RENHDRUM_OK && abi != -100) {
        f = fopen(out_path, "wb");
        if (f) fprintf(f, "RenHDrum doctor\nrenhdrum_report_write: skipped (ABI mismatch)\n");
    } else if (report && report(out_path) == RENHDRUM_OK) {
        f = fopen(out_path, "ab");
    } else {
        f = fopen(out_path, "wb");
        if (f) fprintf(f, "RenHDrum doctor\nrenhdrum_report_write: not available in this DLL\n");
    }
    if (f) {
        fprintf(f, "\nheader_version: 0x%06X\n", (unsigned)RENHDRUM_VERSION);
        fprintf(f, "abi_check: %s\n", abi == RENHDRUM_OK ? "ok" : (abi == -100 ? "missing (old DLL)" : "MISMATCH"));
        write_exe_dir_info(f, dir);
        append_sdl(f);
        fprintf(f, "\nhint: if detailed rumble / HD Haptics does not run, close DS4Windows and disable Steam Input (or quit Steam).\n");
        fclose(f);
    }
    FreeLibrary(h);
    printf("Wrote %s (no user name, machine name, serial or personal paths). Attach it to your issue.\n", out_path);
    printf("Tip: if detailed rumble / HD Haptics does not run, close DS4Windows and disable Steam Input (or quit Steam).\n");
    return abi == RENHDRUM_OK ? 0 : 1;
}

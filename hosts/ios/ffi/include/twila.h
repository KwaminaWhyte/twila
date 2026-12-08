// The Twila runtime's C ABI for the iOS host (hosts/ios/ffi/src/lib.rs).
// Calls run on the main thread. Bytes are owned by the library and valid
// until the next call; strings are freed with twila_free_string.
#ifndef TWILA_H
#define TWILA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct {
    const uint8_t *ptr; // NULL: nothing to apply
    size_t len;
} TwilaBytes;

// `family`: a font file of the app's (`family_len` 0 for the system's).
typedef void (*TwilaMeasureFn)(const uint8_t *text, size_t len, float font, bool bold,
                               const uint8_t *family, size_t family_len,
                               float max_width, float *width, float *height);
// One try of a request, on a worker thread. `headers`: "name: value" lines.
// `body` may be NULL. `to` is NULL unless the body goes to that file (a
// download). Returns malloc'ed "status\nname: value\n...\n\nbody"; status 0
// means no answer (the body says why). `id` is for the two calls below.
typedef char *(*TwilaFetchFn)(uint64_t id, const char *method, const char *url,
                              const char *headers, const uint8_t *body, size_t body_len,
                              const char *to, int32_t timeout_ms);

void twila_set_measure(TwilaMeasureFn f);
void twila_set_fetch(TwilaFetchFn f);
/// How far request `id` has got, 0 to 1. Any thread.
void twila_http_progress(uint64_t id, double fraction);
/// True when request `id` isn't wanted any more (its screen went): stop it.
bool twila_http_cancelled(uint64_t id);

/// Sockets and server-sent events, all on the main thread. `open` connects
/// a WebSocket (`socket` true) or an event stream; `headers` are
/// "name: value" lines. Each says what happens with twila_stream_event.
typedef void (*TwilaStreamOpenFn)(uint64_t id, bool socket, const char *url, const char *headers);
typedef void (*TwilaStreamSendFn)(uint64_t id, const char *text);
typedef void (*TwilaStreamCloseFn)(uint64_t id);
void twila_set_streams(TwilaStreamOpenFn open, TwilaStreamSendFn send, TwilaStreamCloseFn close);
/// On the main thread. kind 0: it opened. 1: a message (`event` an event
/// stream's name or NULL, `event_id` its id or NULL). 2: it closed or
/// couldn't connect (`text` says why). Nothing after `close` is wanted.
TwilaBytes twila_stream_event(uint64_t id, int32_t kind, const char *event, const char *text,
                              const char *event_id);
/// The phone has a connection (NWPathMonitor). Before start too.
TwilaBytes twila_set_online(bool online);

/// Native code (ADR-017): runs `module.name` with `args` (JSON) on the main
/// thread. Returns a malloc'ed string: "=" + the reply as JSON, or "~" to
/// answer later with twila_native_reply; NULL when there's no such function.
typedef char *(*TwilaNativeFn)(uint64_t id, const char *module, const char *name,
                               const char *args);
void twila_set_native(TwilaNativeFn f);
/// A list pulled down: runs its refresh; "refreshing" false comes when done.
TwilaBytes twila_refresh(uint32_t list);
/// A list's last rows came near the screen: runs its more; "loadingMore" false comes when done.
TwilaBytes twila_more(uint32_t list);
/// What swiping a row shows: "label\tstyle" per line (free it), or NULL.
char *twila_row_actions(uint32_t list, uint32_t index);
TwilaBytes twila_row_action(uint32_t list, uint32_t index, uint32_t k);
/// The answer to call `id`. Post it to the main queue; never call it from
/// inside the TwilaNativeFn.
TwilaBytes twila_native_reply(uint64_t id, const char *reply);
/// A native view's event (one of its fn parameters), args a JSON list.
TwilaBytes twila_native_event(uint32_t node, const char *event, const char *args);
void twila_set_files_dir(const char *path);
void twila_set_utc_offset(int64_t seconds);
void twila_set_device_model(const char *model);
void twila_set_rewrites(const char *lines);
TwilaBytes twila_set_dark(bool dark);
/// The phone's language ("fr-FR"): before start, the one to start in.
TwilaBytes twila_set_locale(const char *code);
char *twila_palette(void);
TwilaBytes twila_remount(void);

TwilaBytes twila_start(const char *source, const char *mocks, float width, float height);
TwilaBytes twila_start_embedded(float width, float height);
TwilaBytes twila_reload(const char *source);

TwilaBytes twila_tap(uint32_t node);
/* A gesture on a component: kind 1 double tap, 2 long press, 3 swipe
   (dx, dy), 4 drag and 5 drag end (location, translation, velocity),
   6 pinch (scale, velocity). */
TwilaBytes twila_gesture(uint32_t node, uint32_t kind, float a, float b, float c,
                         float d, float e, float f);
TwilaBytes twila_change_text(uint32_t node, const char *text);
TwilaBytes twila_change_bool(uint32_t node, bool on);
TwilaBytes twila_change_number(uint32_t node, double value);
TwilaBytes twila_bind_row(uint32_t list, int32_t index, int32_t recycled);
TwilaBytes twila_back(void);
/// A link opened the app: its `on open(link)`. Waits if the app hasn't started.
TwilaBytes twila_open(const char *url);
/// The app came to the front ("resume") or went behind ("background").
TwilaBytes twila_lifecycle(const char *event);
/// Something the phone tells the app by itself: "location" with
/// {"latitude":..., "longitude":..., "accuracy":...} (ADR-032); "pushToken"
/// with {"token": ...}, "push" with a message, "backgroundRefresh" (ADR-034);
/// "region" with {"id": ..., "entered": ...} (ADR-037); "purchase" with a
/// transaction (ADR-036). Waits if the app hasn't started.
TwilaBytes twila_device_event(const char *name, const char *args);
/// The phone woke the app in the background: start the built-in program
/// with no screen if nothing runs, then send the event it woke the app for.
/// False with no program.
bool twila_start_background(void);
TwilaBytes twila_tick(double seconds);
TwilaBytes twila_resize(float width, float height);
/// The phone's text size setting: 1 as designed. Before or after start.
TwilaBytes twila_set_text_scale(float scale);
TwilaBytes twila_tab_bar(float room);
/// How much of a tab's page the floating bar covers.
TwilaBytes twila_tab_cover(float cover);
double twila_wake_in(void);
bool twila_busy(void);
/* What the library was built from: a static string, not to be freed. */
const char *twila_build(void);

char *twila_error(void);
char *twila_logs(void);
char *twila_crash_reports(void);
TwilaBytes twila_drive(const char *command);
char *twila_drive_reply(void);
/* After a `relaunch` reply, once the host has cleared its views: start the app over. */
TwilaBytes twila_relaunch(void);
/* A person chose tab `index` of the `Tabs` node `tabs` (the driver sees only that tab). */
TwilaBytes twila_tab_shown(uint32_t tabs, uint32_t index);
TwilaBytes twila_tab_again(uint32_t tabs);

/* Games. A `Canvas` node's `game` prop names the game; its view's layer is a CAMetalLayer. */
void twila_set_assets_dir(const char *path);
bool twila_canvas_attach(uint32_t game, void *metal_layer, float width_px, float height_px, float scale);
void twila_canvas_resize(uint32_t game, float width_px, float height_px, float scale);
/* Every display refresh: run the game on by dt seconds and draw it; ops when the rest of the app changed. */
TwilaBytes twila_canvas_frame(uint32_t game, double dt);
/* phase: 0 down, 1 moved, 2 up; x, y in points within the canvas view. */
void twila_canvas_touch(uint32_t game, int32_t phase, uint64_t id, float x, float y);
void twila_canvas_detach(uint32_t game);
/* Gravity's x and y, -1 to 1. */
void twila_set_tilt(double x, double y);
/* A line for the app's log (`twila drive logs`). */
void twila_note(const char *line);

void twila_free_string(char *s);

// Over-the-air updates (ADR-035). After twila_set_files_dir and before
// start: pick the program; returns the update's assets folder or NULL.
char *twila_updates_launch(void);
// `<url>/<channel>/manifest.json`, or NULL when the app takes no updates.
char *twila_updates_url(void);
// Given the manifest's text: the bundle's address to download, or NULL.
char *twila_updates_wants(const char *manifest);
// Check the downloaded bundle and keep it for the next launch.
bool twila_updates_stage(const char *manifest, const uint8_t *bytes, size_t len);

#endif

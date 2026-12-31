/* A 32-bit VST2 plugin in a process of its own, for a 64-bit host. The host listens on a
   local port; this connects to it twice, once for its main thread and once for its audio
   thread, and then does what it is asked. See src/vst2_32.rs for the other side.

   A request is Ask and then `size` bytes. An answer is Answer, then `size` bytes, then
   `calls` records of what the plugin asked of the host meanwhile: Call and `size` bytes. */

#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <windows.h>
#include <objbase.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct Effect Effect;
typedef intptr_t (*Dispatcher)(Effect *, int32_t, int32_t, intptr_t, void *, float);
typedef void (*Process)(Effect *, float **, float **, int32_t);
struct Effect {
    int32_t magic;
    Dispatcher dispatcher;
    Process process_adding;
    void (*set_parameter)(Effect *, int32_t, float);
    float (*get_parameter)(Effect *, int32_t);
    int32_t programs, params, inputs, outputs, flags;
    void *host, *reserved;
    int32_t initial_delay, unused[2];
    float ratio;
    void *object, *user;
    int32_t id, version;
    Process process;
    void *process_double;
    char future[56];
};

typedef struct { int32_t kind, size, offset, flags, length, note_offset; uint8_t data[8]; } Midi;
typedef struct { int32_t count, reserved; Midi *events[512]; } Events;

enum { DISPATCH, GET, SET, PROCESS };
typedef struct { uint32_t what; int32_t opcode, index, value; float opt; uint32_t size; } Ask;
typedef struct { int32_t result; float value; int32_t delay; uint32_t size, calls; } Answer;
typedef struct { int32_t opcode, index, value; float opt; uint32_t size; } Call;
typedef struct { int32_t magic, params, inputs, outputs, flags, id, delay; } Hello;

enum { OPEN = 0, CLOSE = 1, PARAM_LABEL = 6, PARAM_DISPLAY = 7, PARAM_NAME = 8, SAMPLE_RATE = 10,
       BLOCK_SIZE = 11, EDIT_RECT = 13, EDIT_OPEN = 14, EDIT_CLOSE = 15, EDIT_IDLE = 19,
       GET_CHUNK = 23, SET_CHUNK = 24, EVENTS = 25, EFFECT_NAME = 45, VENDOR = 47 };
enum { AUTOMATE = 0, VERSION = 1, TIME = 7, PLUGIN_EVENTS = 8, IO_CHANGED = 13, SIZE_WINDOW = 15,
       GET_SAMPLE_RATE = 16, GET_BLOCK_SIZE = 17, PRODUCT = 33, UPDATE_DISPLAY = 42,
       /* Ours: the user closed the window. */
       WINDOW_CLOSED = 1000 };

#define ROOM 256
/* It can put its sound where it is told, as all can since VST 2.4. */
#define CAN_REPLACING (1 << 4)
#define MOST 512

/* What waits to go back to the host. What the plugin asks on the audio thread, and what it
   plays, goes with the answers of that thread, and the rest with those of the main thread. */
typedef struct { CRITICAL_SECTION lock; char *bytes; uint32_t used, room, count; } Queue;

static Queue told, played;
static DWORD audio_id;
static Effect *effect;
static double time_now[11];
static float sample_rate = 48000;
static int32_t block_size = 512;
static HWND desk, window, program;

static void queue(Queue *to, int32_t opcode, int32_t index, int32_t value, float opt, const void *data,
                  uint32_t size) {
    Call call = { opcode, index, value, opt, size };
    EnterCriticalSection(&to->lock);
    /* A host that does not ask does not get to fill the memory. */
    if (to->used < (1u << 20)) {
        uint32_t needed = to->used + sizeof call + size;
        if (needed > to->room) {
            to->room = needed * 2;
            to->bytes = realloc(to->bytes, to->room);
        }
        memcpy(to->bytes + to->used, &call, sizeof call);
        if (size) memcpy(to->bytes + to->used + sizeof call, data, size);
        to->used = needed;
        to->count++;
    }
    LeaveCriticalSection(&to->lock);
}

static Queue *here(void) {
    return GetCurrentThreadId() == audio_id ? &played : &told;
}

static void fit(int wide, int tall) {
    RECT rect = { 0, 0, wide, tall };
    AdjustWindowRect(&rect, (DWORD)GetWindowLongW(window, GWL_STYLE), FALSE);
    SetWindowPos(window, NULL, 0, 0, rect.right - rect.left, rect.bottom - rect.top,
                 SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
}

static intptr_t host(Effect *from, int32_t opcode, int32_t index, intptr_t value, void *data, float opt) {
    (void)from;
    switch (opcode) {
    case VERSION: return 2400;
    case PRODUCT: memcpy(data, "noot", 5); return 1;
    case TIME: return (intptr_t)time_now;
    case GET_SAMPLE_RATE: return (intptr_t)sample_rate;
    case GET_BLOCK_SIZE: return block_size;
    case AUTOMATE: queue(here(), opcode, index, 0, opt, NULL, 0); return 0;
    case IO_CHANGED:
    case UPDATE_DISPLAY: queue(here(), opcode, 0, 0, 0, NULL, 0); return 1;
    case SIZE_WINDOW:
        if (window) fit(index, (int)value);
        return 1;
    case PLUGIN_EVENTS: {
        const Events *events = data;
        for (int at = 0; at < events->count && at < MOST; at++)
            queue(&played, opcode, 0, 0, 0, events->events[at], sizeof(Midi));
        return 1;
    }
    default: return 0;
    }
}

static int all(SOCKET socket, void *bytes, uint32_t size, int sending) {
    char *at = bytes;
    while (size) {
        int done = sending ? send(socket, at, (int)size, 0) : recv(socket, at, (int)size, 0);
        if (done <= 0) return 0;
        at += done;
        size -= (uint32_t)done;
    }
    return 1;
}

/* One request and what goes with it, and the answer to it. */
typedef struct {
    Ask ask;
    char *data;
    Answer answer;
    char *out;
    uint32_t room;
} Job;

static char *out_of(Job *job, uint32_t size) {
    if (size > job->room) {
        job->room = size;
        job->out = realloc(job->out, size);
    }
    job->answer.size = size;
    return job->out;
}

static LRESULT CALLBACK editor_proc(HWND at, UINT message, WPARAM wide, LPARAM other) {
    if (message == WM_CLOSE) {
        /* The host asks for the plugin to let go of the window, and then it goes. */
        ShowWindow(at, SW_HIDE);
        queue(&told, WINDOW_CLOSED, 0, 0, 0, NULL, 0);
        return 0;
    }
    return DefWindowProcW(at, message, wide, other);
}

/* As noot-io/src/window_win.rs does for the windows that the program makes: a note key that
   went to the window goes to the program instead, so that it plays while a plugin has the
   keys. Under Wine on Linux there is no window of the program that this could reach. */
static int hand_on_note_key(const MSG *message) {
    static const unsigned char keys[] = { 0x2c, 0x1f, 0x2d, 0x20, 0x2e, 0x2f, 0x22, 0x30, 0x23, 0x31, 0x24, 0x32, 0x33,
                                          0x10, 0x03, 0x11, 0x04, 0x12, 0x13, 0x06, 0x14, 0x07, 0x15, 0x08, 0x16, 0x17 };
    int down = message->message == WM_KEYDOWN, scan = (message->lParam >> 16) & 0x1ff;
    if (!program || !(down || message->message == WM_KEYUP) || scan > 0xff || !memchr(keys, scan, sizeof keys)) return 0;
    if (down && (GetKeyState(VK_CONTROL) < 0 || GetKeyState(VK_MENU) < 0)) return 0;
    wchar_t kind[64] = L"";
    GetClassNameW(message->hwnd, kind, 64);
    _wcslwr_s(kind, 64);
    if (message->hwnd != window && wcsstr(kind, L"edit")) return 0;
    if (message->hwnd != window && !IsChild(window, message->hwnd)) return 0;
    return PostMessageW(program, message->message, message->wParam, message->lParam);
}

static void open_editor(const char *title) {
    wchar_t wide[ROOM] = L"";
    MultiByteToWideChar(CP_UTF8, 0, title, -1, wide, ROOM - 1);
    window = CreateWindowExW(0, L"noot-editor", wide, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                             CW_USEDEFAULT, CW_USEDEFAULT, 640, 480, NULL, NULL, GetModuleHandleW(NULL), NULL);
    effect->dispatcher(effect, EDIT_OPEN, 0, 0, window, 0);
    short *rect = NULL;
    effect->dispatcher(effect, EDIT_RECT, 0, 0, &rect, 0);
    /* top, left, bottom, right */
    if (rect && rect[3] > rect[1] && rect[2] > rect[0]) fit(rect[3] - rect[1], rect[2] - rect[0]);
    ShowWindow(window, SW_SHOWNORMAL);
    SetForegroundWindow(window);
}

static void close_editor(void) {
    if (!window) return;
    effect->dispatcher(effect, EDIT_CLOSE, 0, 0, NULL, 0);
    DestroyWindow(window);
    window = NULL;
}

static void dispatch(Job *job) {
    Ask *ask = &job->ask;
    switch (ask->opcode) {
    case PARAM_LABEL:
    case PARAM_DISPLAY:
    case PARAM_NAME:
    case EFFECT_NAME:
    case VENDOR: {
        char *text = out_of(job, ROOM);
        memset(text, 0, ROOM);
        job->answer.result = (int32_t)effect->dispatcher(effect, ask->opcode, ask->index, 0, text, 0);
        break;
    }
    case GET_CHUNK: {
        void *chunk = NULL;
        intptr_t length = effect->dispatcher(effect, GET_CHUNK, ask->index, 0, &chunk, 0);
        if (length > 0 && chunk) memcpy(out_of(job, (uint32_t)length), chunk, (size_t)length);
        job->answer.result = (int32_t)length;
        break;
    }
    case SET_CHUNK:
        job->answer.result = (int32_t)effect->dispatcher(effect, SET_CHUNK, ask->index, (intptr_t)ask->size,
                                                         job->data, 0);
        break;
    case EVENTS: {
        static Events events;
        events.count = (int32_t)(ask->size / sizeof(Midi));
        if (events.count > MOST) events.count = MOST;
        for (int at = 0; at < events.count; at++) events.events[at] = (Midi *)job->data + at;
        effect->dispatcher(effect, EVENTS, 0, 0, &events, 0);
        break;
    }
    case EDIT_OPEN:
        program = (HWND)(intptr_t)ask->value;
        if (!window) open_editor(job->data);
        break;
    case EDIT_CLOSE: close_editor(); break;
    case EDIT_IDLE:
        if (window) effect->dispatcher(effect, EDIT_IDLE, 0, 0, NULL, 0);
        break;
    default:
        if (ask->opcode == SAMPLE_RATE) sample_rate = ask->opt;
        if (ask->opcode == BLOCK_SIZE) block_size = ask->value;
        if (ask->opcode == CLOSE) close_editor();
        job->answer.result = (int32_t)effect->dispatcher(effect, ask->opcode, ask->index, ask->value, NULL, ask->opt);
    }
}

/* The sound comes and goes one whole channel after another, after the time. */
static void process(Job *job) {
    static float **channels;
    int frames = job->ask.value, inputs = effect->inputs, outputs = effect->outputs;
    if (!channels) channels = malloc((size_t)(inputs + outputs + 1) * sizeof *channels);
    memcpy(time_now, job->data, sizeof time_now);
    float *in = (float *)(job->data + sizeof time_now);
    float *out = (float *)out_of(job, (uint32_t)(outputs * frames) * sizeof *out);
    memset(out, 0, job->answer.size);
    for (int at = 0; at < inputs; at++) channels[at] = in + at * frames;
    for (int at = 0; at < outputs; at++) channels[inputs + at] = out + at * frames;
    /* An older one only adds to what is there, which is nothing here. */
    Process make = effect->flags & CAN_REPLACING ? effect->process : effect->process_adding;
    if (make) make(effect, channels, channels + inputs, frames);
}

static void run(Job *job) {
    job->answer.result = 0;
    job->answer.value = 0;
    job->answer.size = 0;
    switch (job->ask.what) {
    case DISPATCH: dispatch(job); break;
    case GET: job->answer.value = effect->get_parameter(effect, job->ask.index); break;
    case SET: effect->set_parameter(effect, job->ask.index, job->ask.opt); break;
    case PROCESS: process(job); break;
    }
    job->answer.delay = effect->initial_delay;
}

static int take(SOCKET socket, Job *job, char **data, uint32_t *room) {
    if (!all(socket, &job->ask, sizeof job->ask, 0)) return 0;
    if (job->ask.size + 1 > *room) {
        *room = job->ask.size + 1;
        *data = realloc(*data, *room);
    }
    (*data)[job->ask.size] = 0;
    job->data = *data;
    return all(socket, job->data, job->ask.size, 0);
}

static int give(SOCKET socket, Job *job, Queue *waiting) {
    EnterCriticalSection(&waiting->lock);
    char *calls = waiting->bytes;
    uint32_t used = waiting->used;
    job->answer.calls = waiting->count;
    waiting->bytes = NULL;
    waiting->used = waiting->room = waiting->count = 0;
    LeaveCriticalSection(&waiting->lock);
    int ok = all(socket, &job->answer, sizeof job->answer, 1) && all(socket, job->out, job->answer.size, 1) &&
             all(socket, calls, used, 1);
    free(calls);
    return ok;
}

static SOCKET audio_socket, main_socket;

static DWORD WINAPI audio_thread(void *unused) {
    Job job = { 0 };
    char *data = NULL;
    uint32_t room = 0;
    (void)unused;
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    while (take(audio_socket, &job, &data, &room)) {
        run(&job);
        if (!give(audio_socket, &job, &played)) break;
    }
    return 0;
}

/* Hands what comes for the main thread to it, through its windows: they are handled also
   while the plugin has a box of its own up. When the host is gone, so is this. */
static DWORD WINAPI reader_thread(void *unused) {
    Job job = { 0 };
    char *data = NULL;
    uint32_t room = 0;
    (void)unused;
    while (take(main_socket, &job, &data, &room)) {
        SendMessageW(desk, WM_APP, 0, (LPARAM)&job);
        if (!give(main_socket, &job, &told)) break;
    }
    ExitProcess(0);
}

static LRESULT CALLBACK desk_proc(HWND at, UINT message, WPARAM wide, LPARAM other) {
    if (message == WM_APP) {
        run((Job *)other);
        return 0;
    }
    return DefWindowProcW(at, message, wide, other);
}

/* Ends this when the host is gone, also while the plugin hangs, in loading or later: the
   threads above see it only between two requests. It looks at what comes without taking it. */
static DWORD WINAPI watch_thread(void *unused) {
    char next;
    (void)unused;
    while (recv(main_socket, &next, 1, MSG_PEEK) > 0) Sleep(100);
    /* Not ExitProcess: that waits for the loader, which a plugin that hangs may hold. */
    TerminateProcess(GetCurrentProcess(), 0);
    return 0;
}

static SOCKET dial(u_short port) {
    SOCKET made = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    struct sockaddr_in to = { 0 };
    to.sin_family = AF_INET;
    to.sin_port = htons(port);
    to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    BOOL now = TRUE;
    setsockopt(made, IPPROTO_TCP, TCP_NODELAY, (const char *)&now, sizeof now);
    if (connect(made, (struct sockaddr *)&to, sizeof to)) ExitProcess(2);
    return made;
}

static void window_kind(const wchar_t *name, WNDPROC proc) {
    WNDCLASSW kind = { 0 };
    kind.lpfnWndProc = proc;
    kind.hInstance = GetModuleHandleW(NULL);
    kind.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
    kind.lpszClassName = name;
    RegisterClassW(&kind);
}

int wmain(int argc, wchar_t **argv) {
    WSADATA data;
    if (argc != 3 || WSAStartup(MAKEWORD(2, 2), &data)) return 1;
    u_short port = (u_short)_wtoi(argv[1]);
    main_socket = dial(port);
    audio_socket = dial(port);
    CreateThread(NULL, 0, watch_thread, NULL, 0, NULL);
    InitializeCriticalSection(&told.lock);
    InitializeCriticalSection(&played.lock);
    OleInitialize(NULL);
    window_kind(L"noot-desk", desk_proc);
    window_kind(L"noot-editor", editor_proc);
    desk = CreateWindowExW(0, L"noot-desk", L"", 0, 0, 0, 0, 0, HWND_MESSAGE, NULL, GetModuleHandleW(NULL), NULL);

    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    HMODULE library = LoadLibraryExW(argv[2], NULL, LOAD_WITH_ALTERED_SEARCH_PATH);
    if (!library) return 3;
    FARPROC entry = GetProcAddress(library, "VSTPluginMain");
    if (!entry) entry = GetProcAddress(library, "main");
    if (!entry) return 4;
    effect = ((Effect * (*)(intptr_t (*)(Effect *, int32_t, int32_t, intptr_t, void *, float)))entry)(host);
    Hello hello = { 0 };
    if (effect) {
        hello = (Hello){ effect->magic, effect->params, effect->inputs, effect->outputs, effect->flags | CAN_REPLACING,
                         effect->id, effect->initial_delay };
    }
    if (!all(main_socket, &hello, sizeof hello, 1) || !effect) return 5;

    CreateThread(NULL, 0, audio_thread, NULL, 0, &audio_id);
    CreateThread(NULL, 0, reader_thread, NULL, 0, NULL);
    MSG message;
    while (GetMessageW(&message, NULL, 0, 0) > 0) {
        if (hand_on_note_key(&message)) continue;
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    return 0;
}

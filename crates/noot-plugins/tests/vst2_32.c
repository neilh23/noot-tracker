/* The 32-bit VST2 plugin for the tests: what test-plugin/src/vst2.rs is, for the bridge. It
   has the old name of the function that makes it. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

__declspec(dllimport) void __stdcall Sleep(unsigned long);

typedef struct Effect Effect;
typedef intptr_t (*Call)(Effect *, int32_t, int32_t, intptr_t, void *, float);
typedef void (*Process)(Effect *, float **, float **, int32_t);
struct Effect {
    int32_t magic;
    Call dispatcher;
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
    Call call_host;
    float values[3];
    int held;
    uint8_t key;
};

static intptr_t dispatcher(Effect *plugin, int32_t opcode, int32_t index, intptr_t value, void *data, float opt) {
    static const char *names[] = { "Gain", "Moved by notes", "Preset" };
    (void)opt;
    switch (opcode) {
    case 1: free(plugin); break;
    case 6: strcpy(data, "dB"); break;
    case 7: sprintf(data, "%.2f", plugin->values[index]); break;
    case 8: strcpy(data, names[index]); break;
    case 23: *(uint8_t **)data = &plugin->key; return 1;
    case 24:
        if (value == 1) plugin->key = *(uint8_t *)data;
        break;
    case 25: {
        /* The count, a reserved word, and then a pointer to each event. */
        int32_t count = *(int32_t *)data;
        uint8_t **events = (uint8_t **)((int32_t *)data + 2);
        for (int at = 0; at < count; at++) {
            const uint8_t *midi = events[at] + 24;
            if ((midi[0] & 0xf0) == 0x90) {
                plugin->held = 1;
                plugin->key = midi[1];
                plugin->values[1] = plugin->values[2] = 0.75f;
                plugin->call_host(plugin, 0, 1, 0, 0, 0.75f);
                plugin->call_host(plugin, 42, 0, 0, 0, 0);
            } else if ((midi[0] & 0xf0) == 0x80) {
                plugin->held = 0;
            }
        }
        break;
    }
    case 45: strcpy(data, "Test small gain"); break;
    case 47: strcpy(data, "Noot tests"); break;
    }
    return 0;
}

static void set_parameter(Effect *plugin, int32_t index, float value) {
    /* A plugin that dies, for the test of that. */
    if (index == 0 && value == 0.125f) abort();
    plugin->values[index] = value;
}

static float get_parameter(Effect *plugin, int32_t index) {
    return plugin->values[index];
}

static void process(Effect *plugin, float **inputs, float **outputs, int32_t frames) {
    float level = (plugin->held ? 0.25f : 0.0f) + plugin->key * 0.001f;
    for (int side = 0; side < 2; side++)
        for (int at = 0; at < frames; at++)
            outputs[side][at] = inputs[side][at] * plugin->values[0] + level;
}

__declspec(dllexport) Effect *old_main(Call call_host) {
    /* A plugin that never finishes loading, for the test of that. */
    if (getenv("NOOT_TEST_HANG")) Sleep(0xFFFFFFFF);
    Effect *plugin = calloc(1, sizeof *plugin);
    plugin->magic = 0x56737450; /* VstP */
    plugin->dispatcher = dispatcher;
    plugin->set_parameter = set_parameter;
    plugin->get_parameter = get_parameter;
    plugin->programs = 1;
    plugin->params = 3;
    plugin->inputs = plugin->outputs = 2;
    /* A window, which it leaves empty, replacing, and a chunk. */
    plugin->flags = 1 | 1 << 4 | 1 << 5;
    plugin->ratio = 1;
    plugin->id = 0x4E6F6F32; /* Noo2 */
    plugin->version = 1;
    plugin->process = process;
    plugin->call_host = call_host;
    plugin->values[0] = 0.5f;
    return plugin;
}

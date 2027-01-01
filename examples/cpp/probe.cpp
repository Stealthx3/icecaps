// SPDX-License-Identifier: LGPL-2.1-or-later
// Adapted from AudioCaps v1.1.3 examples/cpp/probe.cpp (commit e9dfe6d).
// IceCaps from C++: the C header used directly, with small RAII holders. Same output as probe.c.
// Build: c++ -std=c++17 -Iinclude examples/cpp/probe.cpp -Ltarget/release -licecaps -o probe-cpp
// Run:   LD_LIBRARY_PATH=target/release ./probe-cpp COMBINED_FIXTURE_DIR
#include <cstdio>
#include <memory>
#include <string>

#include "icecaps.h"

namespace {
const char *OPTIONS =
    "{\"audio\":{\"deadline_ms\":0},\"display\":{\"deadline_ms\":0},\"input\":{\"deadline_ms\":0}}";
const char *ONE = "{\"deadline_ms\":0}";
const char *ANSWER[] = {"error", "unknown", "no", "yes"};

template <typename F> std::string own(char *s, F free_fn) {
    std::string out = s ? s : "";
    free_fn(s);
    return out;
}

// Can this film play on an audio output and a display? nullptr for the display means the one the
// bundle links to that output. `linked` turns false when there is none (analog output, or two
// connected displays of one model): list the displays, let the user choose, and pass that id.
int film(const icecaps_snapshot *snap, const char *audio_id, const char *display_id, bool &linked) {
    char *why = nullptr;
    int a = icecaps_can_play(snap, audio_id, display_id, "pipe_wire", "{\"codec\":\"ac3\"}", nullptr,
                             "{\"width\":3840,\"height\":2160,\"frame_rate_millihz\":23976}", &why);
    // Your app reads this with its JSON parser.
    linked = own(why, icecaps_string_free).find("\"display_id\":null") == std::string::npos;
    return a;
}

void films(const icecaps_snapshot *snap) {
    const ac_snapshot *audio = icecaps_audio(snap);
    const dc_snapshot *display = icecaps_display(snap);
    if (!audio || !display) return;
    size_t outputs = ac_snapshot_endpoint_count(audio), linked = 0;
    bool has_display;
    for (size_t k = 0; k < outputs; k++) {
        const char *id = ac_snapshot_endpoint_id(audio, k);
        int a = film(snap, id, nullptr, has_display);
        if (!has_display) continue;
        linked++;
        std::printf("film on %s and its linked display: %s\n", id, ANSWER[a + 2]);
    }
    if (linked || !outputs) return;
    const char *id = ac_snapshot_endpoint_id(audio, 0);
    for (size_t k = 0; k < dc_snapshot_endpoint_count(display); k++) {
        const char *chosen = dc_snapshot_endpoint_id(display, k);
        std::printf("film on %s and %s: %s\n", id, chosen, ANSWER[film(snap, id, chosen, has_display) + 2]);
    }
}

void same_as_direct(const std::string &dir, const icecaps_snapshot *snap) {
    if (ac_context *a = ac_context_new_fixture((dir + "/audio").c_str())) {
        if (icecaps_audio(snap)) {
            ac_snapshot *s = ac_probe(a, nullptr, ONE);
            bool same = own(ac_snapshot_json(s), ac_string_free) ==
                        own(ac_snapshot_json(icecaps_audio(snap)), ac_string_free);
            std::printf("audio pass-through %s\n", same ? "identical" : "DIFFERENT");
            ac_snapshot_free(s);
        }
        ac_context_free(a);
    }
    if (dc_context *d = dc_context_new_fixture((dir + "/display").c_str())) {
        if (icecaps_display(snap)) {
            dc_snapshot *s = dc_probe(d, nullptr, ONE);
            bool same = own(dc_snapshot_json(s), dc_string_free) ==
                        own(dc_snapshot_json(icecaps_display(snap)), dc_string_free);
            std::printf("display pass-through %s\n", same ? "identical" : "DIFFERENT");
            dc_snapshot_free(s);
        }
        dc_context_free(d);
    }
    if (inc_context *i = inc_context_new_fixture((dir + "/input").c_str())) {
        if (icecaps_input(snap)) {
            inc_snapshot *s = inc_probe(i, nullptr, ONE);
            bool same = own(inc_snapshot_json(s), inc_string_free) ==
                        own(inc_snapshot_json(icecaps_input(snap)), inc_string_free);
            std::printf("input pass-through %s\n", same ? "identical" : "DIFFERENT");
            inc_snapshot_free(s);
        }
        inc_context_free(i);
    }
}
} // namespace

int main(int argc, char **argv) {
    std::printf("icecaps %s abi %u schema %s\n", icecaps_version(), icecaps_abi_version(),
                icecaps_schema_version());
    std::printf("audiocaps abi %u schema %s\n", ac_abi_version(), ac_schema_version());
    std::printf("displaycaps abi %u schema %s\n", dc_abi_version(), dc_schema_version());
    std::printf("inputcaps abi %u schema %s\n", inc_abi_version(), inc_schema_version());
    if (argc < 2) {
        std::fprintf(stderr, "usage: probe-cpp COMBINED_FIXTURE_DIR\n");
        return 2;
    }
    std::unique_ptr<icecaps_context, decltype(&icecaps_context_free)> ctx(
        icecaps_context_new_fixture(argv[1]), icecaps_context_free);
    if (!ctx) {
        std::fprintf(stderr, "context: %s\n", icecaps_last_error());
        return 1;
    }
    std::unique_ptr<icecaps_snapshot, decltype(&icecaps_snapshot_free)> snap(
        icecaps_probe(ctx.get(), nullptr, OPTIONS), icecaps_snapshot_free);
    if (!snap) {
        std::fprintf(stderr, "probe: %s\n", icecaps_last_error());
        return 1;
    }
    std::printf("generation %llu\n", static_cast<unsigned long long>(icecaps_snapshot_generation(snap.get())));
    if (const ac_snapshot *audio = icecaps_audio(snap.get())) {
        size_t n = ac_snapshot_endpoint_count(audio);
        std::printf("audio generation %llu endpoints %zu\n",
                    static_cast<unsigned long long>(ac_snapshot_generation(audio)), n);
        for (size_t k = 0; k < n; k++) {
            const char *id = ac_snapshot_endpoint_id(audio, k);
            char *reason = nullptr;
            int a = ac_can_play(audio, id, "pipe_wire", "{\"codec\":\"ac3\"}", &reason);
            std::printf("  %s ac3 %s\n", id, ANSWER[a + 2]);
            ac_string_free(reason);
        }
    }
    if (const dc_snapshot *display = icecaps_display(snap.get())) {
        size_t n = dc_snapshot_endpoint_count(display);
        std::printf("display generation %llu endpoints %zu\n",
                    static_cast<unsigned long long>(dc_snapshot_generation(display)), n);
        for (size_t k = 0; k < n; k++) std::printf("  %s\n", dc_snapshot_endpoint_id(display, k));
    }
    if (const inc_snapshot *input = icecaps_input(snap.get())) {
        size_t n = inc_snapshot_device_count(input);
        std::printf("input generation %llu devices %zu\n",
                    static_cast<unsigned long long>(inc_snapshot_generation(input)), n);
        for (size_t k = 0; k < n; k++) std::printf("  %s\n", inc_snapshot_device_id(input, k));
    }
    films(snap.get());
    std::printf("links %s\n", own(icecaps_links_json(snap.get()), icecaps_string_free).c_str());
    std::printf("combined_bytes %zu\n", own(icecaps_snapshot_json(snap.get()), icecaps_string_free).size());
    same_as_direct(argv[1], snap.get());
    return 0;
}

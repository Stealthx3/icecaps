// SPDX-License-Identifier: LGPL-2.1-or-later
// Adapted from AudioCaps v1.1.3 examples/dotnet/Probe.cs (commit e9dfe6d).
// IceCaps from .NET with P/Invoke (no binding package). Same output as probe.c.
// Build: mcs -out:probe.exe examples/dotnet/Probe.cs   (or dotnet run with Probe.csproj)
// Run:   LD_LIBRARY_PATH=target/release mono probe.exe COMBINED_FIXTURE_DIR
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

static class Native
{
    const string Lib = "icecaps";
    [DllImport(Lib)] public static extern uint icecaps_abi_version();
    [DllImport(Lib)] public static extern IntPtr icecaps_version();
    [DllImport(Lib)] public static extern IntPtr icecaps_schema_version();
    [DllImport(Lib)] public static extern IntPtr icecaps_last_error();
    [DllImport(Lib)] public static extern void icecaps_string_free(IntPtr s);
    [DllImport(Lib)] public static extern IntPtr icecaps_context_new_fixture(string dir);
    [DllImport(Lib)] public static extern void icecaps_context_free(IntPtr ctx);
    [DllImport(Lib)] public static extern IntPtr icecaps_probe(IntPtr ctx, string scope, string options);
    [DllImport(Lib)] public static extern void icecaps_snapshot_free(IntPtr snap);
    [DllImport(Lib)] public static extern ulong icecaps_snapshot_generation(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr icecaps_audio(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr icecaps_display(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr icecaps_input(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr icecaps_links_json(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr icecaps_snapshot_json(IntPtr snap);
    [DllImport(Lib)] public static extern int icecaps_can_play(IntPtr snap, IntPtr audioId, IntPtr displayId, string audioPath, string audioFormat, string displayPath, string content, out IntPtr reasons);

    [DllImport(Lib)] public static extern uint ac_abi_version();
    [DllImport(Lib)] public static extern IntPtr ac_schema_version();
    [DllImport(Lib)] public static extern void ac_string_free(IntPtr s);
    [DllImport(Lib)] public static extern IntPtr ac_context_new_fixture(string dir);
    [DllImport(Lib)] public static extern void ac_context_free(IntPtr ctx);
    [DllImport(Lib)] public static extern IntPtr ac_probe(IntPtr ctx, string scope, string options);
    [DllImport(Lib)] public static extern void ac_snapshot_free(IntPtr snap);
    [DllImport(Lib)] public static extern ulong ac_snapshot_generation(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr ac_snapshot_json(IntPtr snap);
    [DllImport(Lib)] public static extern UIntPtr ac_snapshot_endpoint_count(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr ac_snapshot_endpoint_id(IntPtr snap, UIntPtr index);
    [DllImport(Lib)] public static extern int ac_can_play(IntPtr snap, IntPtr id, string path, string format, out IntPtr reason);

    [DllImport(Lib)] public static extern uint dc_abi_version();
    [DllImport(Lib)] public static extern IntPtr dc_schema_version();
    [DllImport(Lib)] public static extern void dc_string_free(IntPtr s);
    [DllImport(Lib)] public static extern IntPtr dc_context_new_fixture(string dir);
    [DllImport(Lib)] public static extern void dc_context_free(IntPtr ctx);
    [DllImport(Lib)] public static extern IntPtr dc_probe(IntPtr ctx, string scope, string options);
    [DllImport(Lib)] public static extern void dc_snapshot_free(IntPtr snap);
    [DllImport(Lib)] public static extern ulong dc_snapshot_generation(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr dc_snapshot_json(IntPtr snap);
    [DllImport(Lib)] public static extern UIntPtr dc_snapshot_endpoint_count(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr dc_snapshot_endpoint_id(IntPtr snap, UIntPtr index);

    [DllImport(Lib)] public static extern uint inc_abi_version();
    [DllImport(Lib)] public static extern IntPtr inc_schema_version();
    [DllImport(Lib)] public static extern void inc_string_free(IntPtr s);
    [DllImport(Lib)] public static extern IntPtr inc_context_new_fixture(string dir);
    [DllImport(Lib)] public static extern void inc_context_free(IntPtr ctx);
    [DllImport(Lib)] public static extern IntPtr inc_probe(IntPtr ctx, string scope, string options);
    [DllImport(Lib)] public static extern void inc_snapshot_free(IntPtr snap);
    [DllImport(Lib)] public static extern ulong inc_snapshot_generation(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr inc_snapshot_json(IntPtr snap);
    [DllImport(Lib)] public static extern UIntPtr inc_snapshot_device_count(IntPtr snap);
    [DllImport(Lib)] public static extern IntPtr inc_snapshot_device_id(IntPtr snap, UIntPtr index);
}

static class Probe
{
    const string Options = "{\"audio\":{\"deadline_ms\":0},\"display\":{\"deadline_ms\":0},\"input\":{\"deadline_ms\":0}}";
    const string One = "{\"deadline_ms\":0}";
    static readonly string[] Answer = { "error", "unknown", "no", "yes" };

    // Read by hand (as AudioCaps' example does) so it runs on Mono as well as .NET.
    static string Str(IntPtr p)
    {
        if (p == IntPtr.Zero) return "";
        int n = 0;
        while (Marshal.ReadByte(p, n) != 0) n++;
        var b = new byte[n];
        Marshal.Copy(p, b, 0, n);
        return Encoding.UTF8.GetString(b);
    }
    static string Own(IntPtr p, Action<IntPtr> free) { var s = Str(p); free(p); return s; }
    static void Out(string s) => Console.Out.Write(s + "\n");

    // Can this film play on an audio output and a display? IntPtr.Zero for the display means the one
    // the bundle links to that output. `linked` is false when there is none (analog output, or two
    // connected displays of one model): list the displays, let the user choose, and pass that id.
    static int Film(IntPtr snap, IntPtr audioId, IntPtr displayId, out bool linked)
    {
        int a = Native.icecaps_can_play(snap, audioId, displayId, "pipe_wire", "{\"codec\":\"ac3\"}", null,
                                        "{\"width\":3840,\"height\":2160,\"frame_rate_millihz\":23976}", out IntPtr why);
        // Your app reads this with its JSON parser.
        linked = why == IntPtr.Zero || !Own(why, Native.icecaps_string_free).Contains("\"display_id\":null");
        return a;
    }

    static void Films(IntPtr snap)
    {
        IntPtr audio = Native.icecaps_audio(snap), display = Native.icecaps_display(snap);
        if (audio == IntPtr.Zero || display == IntPtr.Zero) return;
        ulong outputs = (ulong)Native.ac_snapshot_endpoint_count(audio), linked = 0;
        for (ulong k = 0; k < outputs; k++)
        {
            IntPtr id = Native.ac_snapshot_endpoint_id(audio, (UIntPtr)k);
            int a = Film(snap, id, IntPtr.Zero, out bool hasDisplay);
            if (!hasDisplay) continue;
            linked++;
            Out($"film on {Str(id)} and its linked display: {Answer[a + 2]}");
        }
        if (linked > 0 || outputs == 0) return;
        IntPtr first = Native.ac_snapshot_endpoint_id(audio, UIntPtr.Zero);
        for (ulong k = 0; k < (ulong)Native.dc_snapshot_endpoint_count(display); k++)
        {
            IntPtr chosen = Native.dc_snapshot_endpoint_id(display, (UIntPtr)k);
            int a = Film(snap, first, chosen, out bool hasDisplay);
            Out($"film on {Str(first)} and {Str(chosen)}: {Answer[a + 2]}");
        }
    }

    static void SameAsDirect(string dir, IntPtr snap)
    {
        IntPtr a = Native.ac_context_new_fixture(Path.Combine(dir, "audio"));
        if (a != IntPtr.Zero && Native.icecaps_audio(snap) != IntPtr.Zero)
        {
            IntPtr s = Native.ac_probe(a, null, One);
            bool same = Own(Native.ac_snapshot_json(s), Native.ac_string_free) ==
                        Own(Native.ac_snapshot_json(Native.icecaps_audio(snap)), Native.ac_string_free);
            Out("audio pass-through " + (same ? "identical" : "DIFFERENT"));
            Native.ac_snapshot_free(s);
        }
        Native.ac_context_free(a);
        IntPtr d = Native.dc_context_new_fixture(Path.Combine(dir, "display"));
        if (d != IntPtr.Zero && Native.icecaps_display(snap) != IntPtr.Zero)
        {
            IntPtr s = Native.dc_probe(d, null, One);
            bool same = Own(Native.dc_snapshot_json(s), Native.dc_string_free) ==
                        Own(Native.dc_snapshot_json(Native.icecaps_display(snap)), Native.dc_string_free);
            Out("display pass-through " + (same ? "identical" : "DIFFERENT"));
            Native.dc_snapshot_free(s);
        }
        Native.dc_context_free(d);
        IntPtr i = Native.inc_context_new_fixture(Path.Combine(dir, "input"));
        if (i != IntPtr.Zero && Native.icecaps_input(snap) != IntPtr.Zero)
        {
            IntPtr s = Native.inc_probe(i, null, One);
            bool same = Own(Native.inc_snapshot_json(s), Native.inc_string_free) ==
                        Own(Native.inc_snapshot_json(Native.icecaps_input(snap)), Native.inc_string_free);
            Out("input pass-through " + (same ? "identical" : "DIFFERENT"));
            Native.inc_snapshot_free(s);
        }
        Native.inc_context_free(i);
    }

    static int Main(string[] args)
    {
        Console.SetOut(new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true, NewLine = "\n" });
        Out($"icecaps {Str(Native.icecaps_version())} abi {Native.icecaps_abi_version()} schema {Str(Native.icecaps_schema_version())}");
        Out($"audiocaps abi {Native.ac_abi_version()} schema {Str(Native.ac_schema_version())}");
        Out($"displaycaps abi {Native.dc_abi_version()} schema {Str(Native.dc_schema_version())}");
        Out($"inputcaps abi {Native.inc_abi_version()} schema {Str(Native.inc_schema_version())}");
        if (args.Length < 1) { Console.Error.WriteLine("usage: probe.exe COMBINED_FIXTURE_DIR"); return 2; }
        IntPtr ctx = Native.icecaps_context_new_fixture(args[0]);
        if (ctx == IntPtr.Zero) { Console.Error.WriteLine("context: " + Str(Native.icecaps_last_error())); return 1; }
        IntPtr snap = Native.icecaps_probe(ctx, null, Options);
        if (snap == IntPtr.Zero) { Console.Error.WriteLine("probe: " + Str(Native.icecaps_last_error())); return 1; }
        Out($"generation {Native.icecaps_snapshot_generation(snap)}");
        IntPtr audio = Native.icecaps_audio(snap);
        if (audio != IntPtr.Zero)
        {
            ulong n = (ulong)Native.ac_snapshot_endpoint_count(audio);
            Out($"audio generation {Native.ac_snapshot_generation(audio)} endpoints {n}");
            for (ulong k = 0; k < n; k++)
            {
                IntPtr id = Native.ac_snapshot_endpoint_id(audio, (UIntPtr)k);
                int a = Native.ac_can_play(audio, id, "pipe_wire", "{\"codec\":\"ac3\"}", out IntPtr reason);
                Out($"  {Str(id)} ac3 {Answer[a + 2]}");
                Native.ac_string_free(reason);
            }
        }
        IntPtr display = Native.icecaps_display(snap);
        if (display != IntPtr.Zero)
        {
            ulong n = (ulong)Native.dc_snapshot_endpoint_count(display);
            Out($"display generation {Native.dc_snapshot_generation(display)} endpoints {n}");
            for (ulong k = 0; k < n; k++) Out("  " + Str(Native.dc_snapshot_endpoint_id(display, (UIntPtr)k)));
        }
        IntPtr input = Native.icecaps_input(snap);
        if (input != IntPtr.Zero)
        {
            ulong n = (ulong)Native.inc_snapshot_device_count(input);
            Out($"input generation {Native.inc_snapshot_generation(input)} devices {n}");
            for (ulong k = 0; k < n; k++) Out("  " + Str(Native.inc_snapshot_device_id(input, (UIntPtr)k)));
        }
        Films(snap);
        Out("links " + Own(Native.icecaps_links_json(snap), Native.icecaps_string_free));
        Out("combined_bytes " + Encoding.UTF8.GetByteCount(Own(Native.icecaps_snapshot_json(snap), Native.icecaps_string_free)));
        SameAsDirect(args[0], snap);
        Native.icecaps_snapshot_free(snap);
        Native.icecaps_context_free(ctx);
        return 0;
    }
}

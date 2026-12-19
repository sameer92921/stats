import 'dart:convert';
import 'dart:io';

import '../models/telemetry.dart';

/// Lightweight bridge to the Rust `stats` telemetry binary.
class TelemetryService {
  String _resolveBinary() {
    for (final path in const [
      '/opt/homebrew/bin/stats',
      '/Applications/Stats.app/Contents/MacOS/Stats',
    ]) {
      if (File(path).existsSync()) return path;
    }
    return 'stats';
  }

  Future<TelemetrySnapshot?> fetchSnapshot() async {
    try {
      final res = await Process.run(_resolveBinary(), const ['--json']);
      if (res.exitCode != 0) return null;
      final raw = (res.stdout as String).trim();
      if (raw.isEmpty) return null;
      return TelemetrySnapshot.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    } catch (_) {
      return null;
    }
  }

  Future<void> resetNetToday() async {
    try {
      await Process.run(_resolveBinary(), const ['--reset-net-today']);
    } catch (_) {}
  }

  Future<void> resetNetAll() async {
    try {
      await Process.run(_resolveBinary(), const ['--reset-net-all']);
    } catch (_) {}
  }
}

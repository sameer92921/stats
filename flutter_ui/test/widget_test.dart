import 'package:flutter_test/flutter_test.dart';
import 'package:stats_ui/models/telemetry.dart';

void main() {
  test('fmtBytes formats sizes cleanly', () {
    expect(fmtBytes(500), '500 B');
    expect(fmtBytes(2048), '2 KB');
    expect(fmtBytes(1024 * 1024 * 3), '3.0 MB');
  });

  test('fmtDuration formats durations cleanly', () {
    expect(fmtDuration(90), '1m');
    expect(fmtDuration(3720), '1h 2m');
    expect(fmtDuration(90060), '1d 1h 1m');
  });
}

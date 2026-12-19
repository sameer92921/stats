import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';

import 'models/telemetry.dart';
import 'services/telemetry_service.dart';
import 'widgets/charts.dart';

void main() {
  runApp(const StatsFlutterApp());
}

class StatsFlutterApp extends StatelessWidget {
  const StatsFlutterApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Stats',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark(useMaterial3: true).copyWith(
        scaffoldBackgroundColor: StatsColors.bg,
        colorScheme: const ColorScheme.dark(
          primary: StatsColors.blue,
          secondary: StatsColors.teal,
          surface: StatsColors.card,
        ),
        dividerColor: StatsColors.border,
      ),
      home: const StatsHomePage(),
    );
  }
}

enum _Page {
  overview,
  cpu,
  gpu,
  ram,
  disk,
  net,
  sensors,
  battery,
  bluetooth,
  clock,
  remote,
  settings,
}

enum _NetMode { allTime, today, live, daily }

class StatsHomePage extends StatefulWidget {
  const StatsHomePage({super.key});

  @override
  State<StatsHomePage> createState() => _StatsHomePageState();
}

class _StatsHomePageState extends State<StatsHomePage> {
  final _service = TelemetryService();
  TelemetrySnapshot? _snap;
  final List<double> _cpuHist = [];
  final List<double> _gpuHist = [];
  final List<double> _ramHist = [];
  final List<double> _downHist = [];
  final List<double> _upHist = [];
  Map<String, (int, int)> _prevAppBytes = {};

  _Page _page = _Page.overview;
  _NetMode _netMode = _NetMode.allTime;
  int _dateIdx = 0;
  String _search = '';
  int _refreshSecs = 2;
  Timer? _timer;
  bool _polling = false;

  @override
  void initState() {
    super.initState();
    _poll();
    _restartTimer();
  }

  void _restartTimer() {
    _timer?.cancel();
    _timer = Timer.periodic(Duration(seconds: _refreshSecs), (_) => _poll());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _poll() async {
    if (_polling) return;
    _polling = true;
    final snap = await _service.fetchSnapshot();
    _polling = false;
    if (!mounted || snap == null) return;

    setState(() {
      _snap = snap;
      _push(_cpuHist, snap.cpu.totalPct);
      _push(_gpuHist, snap.gpu.utilizationPct);
      _push(_ramHist, snap.ram.usedPct);

      // Compute smooth delta rates for chart if single-shot JSON returned 0
      double dl = snap.net.downloadBps;
      double ul = snap.net.uploadBps;
      if (dl == 0 && ul == 0 && _prevAppBytes.isNotEmpty) {
        int dIn = 0, dOut = 0;
        for (final a in snap.net.apps) {
          final prev = _prevAppBytes[a.appName];
          if (prev != null) {
            if (a.cumulativeIn >= prev.$1) dIn += a.cumulativeIn - prev.$1;
            if (a.cumulativeOut >= prev.$2) dOut += a.cumulativeOut - prev.$2;
          }
        }
        dl = dIn / _refreshSecs;
        ul = dOut / _refreshSecs;
      }
      _prevAppBytes = {
        for (final a in snap.net.apps) a.appName: (a.cumulativeIn, a.cumulativeOut),
      };
      _push(_downHist, dl);
      _push(_upHist, ul);
    });
  }

  void _push(List<double> list, double val) {
    if (list.length >= 60) list.removeAt(0);
    list.add(val);
  }

  Future<void> _confirmReset(bool allTime) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: StatsColors.card,
        title: Text(allTime ? 'Reset All-Time Data?' : "Reset Today's Data?"),
        content: Text(
          allTime
              ? 'This clears cumulative and daily network usage history for all apps.'
              : "This clears today's per-app network usage counters.",
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
          FilledButton(
            style: FilledButton.styleFrom(backgroundColor: StatsColors.coral),
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Reset'),
          ),
        ],
      ),
    );
    if (ok != true) return;
    if (allTime) {
      await _service.resetNetAll();
    } else {
      await _service.resetNetToday();
    }
    await _poll();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Row(
        children: [
          _buildSidebar(),
          Container(width: 1, color: StatsColors.border),
          Expanded(
            child: _snap == null
                ? const Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        CircularProgressIndicator(color: StatsColors.blue),
                        SizedBox(height: 14),
                        Text('Loading live system telemetry…', style: TextStyle(color: StatsColors.muted)),
                      ],
                    ),
                  )
                : _buildPage(_snap!),
          ),
        ],
      ),
    );
  }

  Widget _buildSidebar() {
    final s = _snap;
    final items = <(_Page, IconData, String, String?)>[
      (_Page.overview, Icons.dashboard_rounded, 'Overview', null),
      (_Page.cpu, Icons.memory_rounded, 'CPU', s == null ? null : '${s.cpu.totalPct.round()}%'),
      (_Page.gpu, Icons.developer_board_rounded, 'GPU', s == null ? null : '${s.gpu.utilizationPct.round()}%'),
      (_Page.ram, Icons.storage_rounded, 'Memory', s == null ? null : '${s.ram.usedPct.round()}%'),
      (_Page.disk, Icons.disc_full_rounded, 'Disk', s == null ? null : '${s.disk.primaryUsedPct.round()}%'),
      (_Page.net, Icons.wifi_rounded, 'Network', s == null ? null : fmtBytes(s.net.todayTotal)),
      (_Page.sensors, Icons.thermostat_rounded, 'Sensors', s?.sensors.maxTempC == null ? null : '${s!.sensors.maxTempC!.round()}°'),
      (_Page.battery, Icons.battery_charging_full_rounded, 'Battery', s == null || !s.battery.present ? null : '${s.battery.levelPct.round()}%'),
      (_Page.bluetooth, Icons.bluetooth_rounded, 'Bluetooth', s == null ? null : '${s.bluetooth.connectedCount}'),
      (_Page.clock, Icons.schedule_rounded, 'Clock', null),
      (_Page.remote, Icons.api_rounded, 'Remote API', s?.remote.running == true ? 'ON' : null),
      (_Page.settings, Icons.tune_rounded, 'Settings', null),
    ];

    return Container(
      width: 210,
      color: StatsColors.sidebar,
      padding: const EdgeInsets.fromLTRB(12, 20, 12, 16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Padding(
            padding: EdgeInsets.symmetric(horizontal: 10),
            child: Row(
              children: [
                Icon(Icons.monitor_heart_rounded, color: StatsColors.blue, size: 22),
                SizedBox(width: 8),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text('Stats', style: TextStyle(fontSize: 16, fontWeight: FontWeight.w700, color: StatsColors.text)),
                    Text('Rust • Flutter', style: TextStyle(fontSize: 10.5, color: StatsColors.muted)),
                  ],
                ),
              ],
            ),
          ),
          const SizedBox(height: 18),
          Expanded(
            child: ListView(
              children: items.map((e) {
                final selected = _page == e.$1;
                return Padding(
                  padding: const EdgeInsets.only(bottom: 3),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(9),
                    onTap: () => setState(() => _page = e.$1),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                      decoration: BoxDecoration(
                        color: selected ? StatsColors.blue.withValues(alpha: 0.16) : Colors.transparent,
                        borderRadius: BorderRadius.circular(9),
                      ),
                      child: Row(
                        children: [
                          Icon(e.$2, size: 17, color: selected ? StatsColors.blue : StatsColors.muted),
                          const SizedBox(width: 10),
                          Expanded(
                            child: Text(
                              e.$3,
                              style: TextStyle(
                                fontSize: 13,
                                fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                                color: selected ? StatsColors.text : StatsColors.muted,
                              ),
                            ),
                          ),
                          if (e.$4 != null)
                            Text(
                              e.$4!,
                              style: TextStyle(
                                fontSize: 11,
                                fontWeight: FontWeight.w600,
                                color: selected ? StatsColors.blue : StatsColors.muted,
                                fontFeatures: const [FontFeature.tabularFigures()],
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                );
              }).toList(),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildPage(TelemetrySnapshot s) {
    return Padding(
      padding: const EdgeInsets.all(24),
      child: switch (_page) {
        _Page.overview => _overviewPage(s),
        _Page.cpu => _cpuPage(s),
        _Page.gpu => _gpuPage(s),
        _Page.ram => _ramPage(s),
        _Page.disk => _diskPage(s),
        _Page.net => _netPage(s),
        _Page.sensors => _sensorsPage(s),
        _Page.battery => _batteryPage(s),
        _Page.bluetooth => _bluetoothPage(s),
        _Page.clock => _clockPage(s),
        _Page.remote => _remotePage(s),
        _Page.settings => _settingsPage(s),
      },
    );
  }

  Widget _header(String title, String subtitle, {Widget? trailing}) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 18),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title, style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w700, color: StatsColors.text)),
                const SizedBox(height: 2),
                Text(subtitle, style: const TextStyle(fontSize: 12, color: StatsColors.muted)),
              ],
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }

  Widget _overviewPage(TelemetrySnapshot s) {
    final maxNet = [..._downHist, ..._upHist].fold(16384.0, math.max);
    final maxApp = s.net.apps.isEmpty ? 1 : math.max(1, s.net.apps.first.cumulativeTotal);
    return ListView(
      children: [
        _header(
          'Overview',
          '${s.cpu.model}  •  Uptime ${fmtDuration(s.cpu.uptimeSecs)}  •  Updated ${s.timestamp}',
          trailing: IconButton(
            tooltip: 'Refresh now',
            onPressed: _poll,
            icon: const Icon(Icons.refresh_rounded, color: StatsColors.muted),
          ),
        ),
        Row(
          children: [
            Expanded(child: _kpiCard('CPU', s.cpu.totalPct, '${s.cpu.logicalCores} cores', StatsColors.blue)),
            const SizedBox(width: 12),
            Expanded(child: _kpiCard('GPU', s.gpu.utilizationPct, s.gpu.name, StatsColors.purple)),
            const SizedBox(width: 12),
            Expanded(child: _kpiCard('MEMORY', s.ram.usedPct, '${fmtBytes(s.ram.usedBytes)} / ${fmtBytes(s.ram.totalBytes)}', StatsColors.green)),
            const SizedBox(width: 12),
            Expanded(child: _kpiCard('DISK', s.disk.primaryUsedPct, '${fmtBytes(s.disk.primaryFreeBytes)} free', StatsColors.amber)),
          ],
        ),
        const SizedBox(height: 14),
        Row(
          children: [
            Expanded(
              child: StatCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        const Text('CPU History', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                        Text('${s.cpu.totalPct.toStringAsFixed(1)}%', style: const TextStyle(color: StatsColors.blue, fontWeight: FontWeight.w600)),
                      ],
                    ),
                    const SizedBox(height: 12),
                    AreaChart(values: _cpuHist, maxVal: 100, color: StatsColors.blue, height: 96),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: StatCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        const Text('Network Live', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
                        Text(
                          '↓ ${fmtSpeed(_downHist.isEmpty ? 0 : _downHist.last)}  ↑ ${fmtSpeed(_upHist.isEmpty ? 0 : _upHist.last)}',
                          style: const TextStyle(color: StatsColors.teal, fontSize: 11.5, fontWeight: FontWeight.w600),
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),
                    AreaChart(
                      values: _downHist,
                      secondaryValues: _upHist,
                      maxVal: maxNet,
                      color: StatsColors.teal,
                      secondaryColor: StatsColors.coral,
                      height: 96,
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  const Text('Top Apps — Data Usage', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
                  Text(
                    'Today ${fmtBytes(s.net.todayTotal)}  •  All-Time ${fmtBytes(s.net.cumulativeTotal)}',
                    style: const TextStyle(fontSize: 12, color: StatsColors.muted),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              for (final app in s.net.apps.take(6))
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 6),
                  child: Row(
                    children: [
                      Container(
                        width: 7,
                        height: 7,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: app.isRunning ? StatsColors.green : StatsColors.muted,
                        ),
                      ),
                      const SizedBox(width: 10),
                      SizedBox(
                        width: 170,
                        child: Text(app.appName, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12.5)),
                      ),
                      Expanded(child: UsageBar(ratio: app.cumulativeTotal / maxApp, color: StatsColors.teal)),
                      const SizedBox(width: 14),
                      SizedBox(
                        width: 82,
                        child: Text(fmtBytes(app.todayTotal), textAlign: TextAlign.right, style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
                      ),
                      SizedBox(
                        width: 86,
                        child: Text(fmtBytes(app.cumulativeTotal), textAlign: TextAlign.right, style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600)),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _kpiCard(String label, double pct, String sub, Color color) {
    return StatCard(
      child: Column(
        children: [
          Align(
            alignment: Alignment.centerLeft,
            child: Text(label, style: const TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: StatsColors.muted, letterSpacing: 0.6)),
          ),
          const SizedBox(height: 10),
          RingGauge(percent: pct, color: color, size: 78),
          const SizedBox(height: 10),
          Text(sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
        ],
      ),
    );
  }

  Widget _cpuPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('CPU', '${s.cpu.model}  •  ${s.cpu.physicalCores} physical / ${s.cpu.logicalCores} logical cores'),
        Row(
          children: [
            StatCard(
              child: SizedBox(
                width: 170,
                child: Column(
                  children: [
                    RingGauge(percent: s.cpu.totalPct, color: StatsColors.blue, size: 108, strokeWidth: 9),
                    const SizedBox(height: 12),
                    Text('User ${s.cpu.userPct.toStringAsFixed(1)}%  •  Sys ${s.cpu.systemPct.toStringAsFixed(1)}%',
                        style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: StatCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        const Text('CPU History', style: TextStyle(fontWeight: FontWeight.w600)),
                        Text(
                          s.cpu.loadAvg.length == 3
                              ? 'Load ${s.cpu.loadAvg.map((v) => v.toStringAsFixed(2)).join(' / ')}'
                              : '',
                          style: const TextStyle(fontSize: 11.5, color: StatsColors.muted),
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),
                    AreaChart(values: _cpuHist, maxVal: 100, color: StatsColors.blue, height: 116),
                  ],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Per-Core Utilization', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 14),
              Row(
                children: [
                  for (int i = 0; i < s.cpu.perCorePct.length; i++)
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 4),
                        child: Column(
                          children: [
                            Container(
                              height: 76,
                              alignment: Alignment.bottomCenter,
                              decoration: BoxDecoration(
                                color: Colors.white.withValues(alpha: 0.06),
                                borderRadius: BorderRadius.circular(6),
                              ),
                              child: FractionallySizedBox(
                                heightFactor: (s.cpu.perCorePct[i] / 100).clamp(0.03, 1.0),
                                child: Container(
                                  decoration: BoxDecoration(
                                    color: StatsColors.blue,
                                    borderRadius: BorderRadius.circular(6),
                                  ),
                                ),
                              ),
                            ),
                            const SizedBox(height: 6),
                            Text('C${i + 1}', style: const TextStyle(fontSize: 10.5, color: StatsColors.muted)),
                          ],
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Top CPU Processes', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 10),
              for (final p in s.cpu.topProcesses)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 5),
                  child: Row(
                    children: [
                      SizedBox(width: 220, child: Text(p.name, overflow: TextOverflow.ellipsis)),
                      Expanded(child: UsageBar(ratio: p.usagePct / 100, color: StatsColors.blue)),
                      const SizedBox(width: 12),
                      SizedBox(width: 60, child: Text('${p.usagePct.toStringAsFixed(1)}%', textAlign: TextAlign.right)),
                    ],
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _gpuPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('GPU', '${s.gpu.name}  •  ${s.gpu.vendor}'),
        Row(
          children: [
            StatCard(
              child: SizedBox(
                width: 190,
                child: Column(
                  children: [
                    RingGauge(percent: s.gpu.utilizationPct, color: StatsColors.purple, size: 112, strokeWidth: 9.5),
                    const SizedBox(height: 10),
                    const Text('Device Utilization', style: TextStyle(fontSize: 12, color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: StatCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('GPU History', style: TextStyle(fontWeight: FontWeight.w600)),
                    const SizedBox(height: 12),
                    AreaChart(values: _gpuHist, maxVal: 100, color: StatsColors.purple, height: 118),
                  ],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            children: [
              _kvRow('Renderer Utilization', '${s.gpu.rendererPct.toStringAsFixed(1)}%'),
              _kvRow('Tiler Utilization', '${s.gpu.tilerPct.toStringAsFixed(1)}%'),
              _kvRow('In-Use Memory', fmtBytes(s.gpu.inUseBytes)),
              _kvRow('Allocated Memory', fmtBytes(s.gpu.allocatedBytes)),
              _kvRow('Cores', s.gpu.cores?.toString() ?? 'N/A'),
            ],
          ),
        ),
      ],
    );
  }

  Widget _ramPage(TelemetrySnapshot s) {
    final total = math.max(1, s.ram.totalBytes);
    final maxProc = s.ram.topProcesses.isEmpty ? 1 : math.max(1, s.ram.topProcesses.first.bytes);
    return ListView(
      children: [
        _header(
          'Memory (RAM)',
          '${fmtBytes(s.ram.usedBytes)} / ${fmtBytes(s.ram.totalBytes)} used  •  Pressure: ${s.ram.pressureLevel}',
        ),
        Row(
          children: [
            StatCard(
              child: SizedBox(
                width: 180,
                child: Column(
                  children: [
                    RingGauge(percent: s.ram.usedPct, color: StatsColors.green, size: 108, strokeWidth: 9),
                    const SizedBox(height: 10),
                    Text('Swap: ${fmtBytes(s.ram.swapUsedBytes)}', style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: StatCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('RAM History', style: TextStyle(fontWeight: FontWeight.w600)),
                    const SizedBox(height: 12),
                    AreaChart(values: _ramHist, maxVal: 100, color: StatsColors.green, height: 116),
                  ],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Memory Composition', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 12),
              ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: SizedBox(
                  height: 18,
                  child: Row(
                    children: [
                      _memSeg(s.ram.appBytes / total, StatsColors.blue),
                      _memSeg(s.ram.wiredBytes / total, StatsColors.coral),
                      _memSeg(s.ram.compressedBytes / total, StatsColors.amber),
                      _memSeg(s.ram.cachedBytes / total, StatsColors.purple),
                      _memSeg(s.ram.freeBytes / total, StatsColors.green.withValues(alpha: 0.45)),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 18,
                runSpacing: 8,
                children: [
                  _legend('App', fmtBytes(s.ram.appBytes), StatsColors.blue),
                  _legend('Wired', fmtBytes(s.ram.wiredBytes), StatsColors.coral),
                  _legend('Compressed', fmtBytes(s.ram.compressedBytes), StatsColors.amber),
                  _legend('Cached', fmtBytes(s.ram.cachedBytes), StatsColors.purple),
                  _legend('Free', fmtBytes(s.ram.freeBytes), StatsColors.green),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 14),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Top Memory Processes', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 10),
              for (final p in s.ram.topProcesses)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 5),
                  child: Row(
                    children: [
                      SizedBox(width: 220, child: Text(p.name, overflow: TextOverflow.ellipsis)),
                      Expanded(child: UsageBar(ratio: p.bytes / maxProc, color: StatsColors.green)),
                      const SizedBox(width: 12),
                      SizedBox(width: 82, child: Text(fmtBytes(p.bytes), textAlign: TextAlign.right)),
                    ],
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _memSeg(double frac, Color col) {
    final flex = math.max(0, (frac * 1000).round());
    if (flex == 0) return const SizedBox.shrink();
    return Expanded(flex: flex, child: Container(color: col));
  }

  Widget _legend(String label, String val, Color col) => Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(width: 8, height: 8, decoration: BoxDecoration(color: col, shape: BoxShape.circle)),
          const SizedBox(width: 6),
          Text('$label $val', style: const TextStyle(fontSize: 12, color: StatsColors.muted)),
        ],
      );

  Widget _diskPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Disk & Storage', 'Read ${fmtSpeed(s.disk.readBps)}  •  Write ${fmtSpeed(s.disk.writeBps)}'),
        for (final v in s.disk.volumes) ...[
          StatCard(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text(v.name, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
                    Text(
                      '${v.usedPct.toStringAsFixed(1)}% used  •  ${fmtBytes(v.freeBytes)} free of ${fmtBytes(v.totalBytes)}',
                      style: const TextStyle(fontSize: 12, color: StatsColors.amber),
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                Text(v.mountPoint, style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
                const SizedBox(height: 12),
                UsageBar(ratio: v.usedPct / 100, color: StatsColors.amber, height: 11),
              ],
            ),
          ),
          const SizedBox(height: 12),
        ],
      ],
    );
  }

  Widget _netPage(TelemetrySnapshot s) {
    final dates = s.net.availableDates.isEmpty ? [s.net.todayDate] : s.net.availableDates;
    final safeIdx = _dateIdx.clamp(0, dates.length - 1);
    final selectedDate = dates[safeIdx];

    List<AppNetUsage> rows = _netMode == _NetMode.daily
        ? List.of(s.net.dailyByDate[selectedDate] ?? const [])
        : List.of(s.net.apps);

    if (_search.trim().isNotEmpty) {
      final q = _search.trim().toLowerCase();
      rows = rows.where((a) => a.appName.toLowerCase().contains(q)).toList();
    }

    rows.sort((a, b) => switch (_netMode) {
          _NetMode.allTime => b.cumulativeTotal.compareTo(a.cumulativeTotal),
          _NetMode.today || _NetMode.daily => b.todayTotal.compareTo(a.todayTotal),
          _NetMode.live => b.liveTotalBps.compareTo(a.liveTotalBps),
        });

    final maxVal = rows.isEmpty
        ? 1.0
        : math.max(
            1.0,
            switch (_netMode) {
              _NetMode.allTime => rows.first.cumulativeTotal.toDouble(),
              _NetMode.today || _NetMode.daily => rows.first.todayTotal.toDouble(),
              _NetMode.live => rows.first.liveTotalBps,
            },
          );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _header(
          'Network & Per-App Data',
          'Interface ${s.net.interfaceName} (${s.net.localIp})  •  Tracking since ${s.net.resetAt}',
          trailing: Row(
            children: [
              OutlinedButton(
                onPressed: () => _confirmReset(false),
                child: const Text('Reset Today'),
              ),
              const SizedBox(width: 8),
              OutlinedButton(
                style: OutlinedButton.styleFrom(foregroundColor: StatsColors.coral),
                onPressed: () => _confirmReset(true),
                child: const Text('Reset All'),
              ),
            ],
          ),
        ),
        Row(
          children: [
            Expanded(
              child: StatCard(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('LIVE SPEED', style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted)),
                    const SizedBox(height: 6),
                    Text(
                      '↓ ${fmtSpeed(_downHist.isEmpty ? 0 : _downHist.last)}  ↑ ${fmtSpeed(_upHist.isEmpty ? 0 : _upHist.last)}',
                      style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w700, color: StatsColors.teal),
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: StatCard(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('TODAY TOTAL', style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted)),
                    const SizedBox(height: 4),
                    Text(fmtBytes(s.net.todayTotal), style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w700)),
                    Text('↓ ${fmtBytes(s.net.todayTotalIn)}  •  ↑ ${fmtBytes(s.net.todayTotalOut)}', style: const TextStyle(fontSize: 11, color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: StatCard(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('ALL-TIME CUMULATIVE', style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted)),
                    const SizedBox(height: 4),
                    Text(fmtBytes(s.net.cumulativeTotal), style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w700, color: StatsColors.blue)),
                    Text('↓ ${fmtBytes(s.net.cumulativeTotalIn)}  •  ↑ ${fmtBytes(s.net.cumulativeTotalOut)}', style: const TextStyle(fontSize: 11, color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        Row(
          children: [
            SegmentedButton<_NetMode>(
              segments: const [
                ButtonSegment(value: _NetMode.allTime, label: Text('All Time')),
                ButtonSegment(value: _NetMode.today, label: Text('Today')),
                ButtonSegment(value: _NetMode.live, label: Text('Live')),
                ButtonSegment(value: _NetMode.daily, label: Text('Daily')),
              ],
              selected: {_netMode},
              onSelectionChanged: (v) => setState(() => _netMode = v.first),
            ),
            if (_netMode == _NetMode.daily) ...[
              const SizedBox(width: 10),
              IconButton(
                onPressed: safeIdx < dates.length - 1 ? () => setState(() => _dateIdx = safeIdx + 1) : null,
                icon: const Icon(Icons.chevron_left_rounded),
              ),
              Text(selectedDate, style: const TextStyle(fontWeight: FontWeight.w600)),
              IconButton(
                onPressed: safeIdx > 0 ? () => setState(() => _dateIdx = safeIdx - 1) : null,
                icon: const Icon(Icons.chevron_right_rounded),
              ),
            ],
            const Spacer(),
            SizedBox(
              width: 210,
              height: 36,
              child: TextField(
                onChanged: (v) => setState(() => _search = v),
                decoration: InputDecoration(
                  hintText: 'Filter apps…',
                  prefixIcon: const Icon(Icons.search_rounded, size: 17),
                  contentPadding: const EdgeInsets.symmetric(vertical: 0, horizontal: 10),
                  filled: true,
                  fillColor: StatsColors.card,
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(9),
                    borderSide: const BorderSide(color: StatsColors.border),
                  ),
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 12),
        Expanded(
          child: StatCard(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
            child: Column(
              children: [
                Row(
                  children: [
                    const SizedBox(width: 18),
                    const SizedBox(width: 185, child: Text('APPLICATION', style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted))),
                    const Expanded(child: SizedBox()),
                    const SizedBox(width: 90, child: Text('DOWNLOAD', textAlign: TextAlign.right, style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted))),
                    const SizedBox(width: 90, child: Text('UPLOAD', textAlign: TextAlign.right, style: TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted))),
                    SizedBox(
                      width: 96,
                      child: Text(
                        _netMode == _NetMode.live ? 'RATE' : 'TOTAL',
                        textAlign: TextAlign.right,
                        style: const TextStyle(fontSize: 10.5, fontWeight: FontWeight.w700, color: StatsColors.muted),
                      ),
                    ),
                  ],
                ),
                const Divider(height: 16),
                Expanded(
                  child: ListView.builder(
                    itemCount: rows.length,
                    itemBuilder: (_, i) {
                      final app = rows[i];
                      final (dl, ul, tot, v) = switch (_netMode) {
                        _NetMode.allTime => (fmtBytes(app.cumulativeIn), fmtBytes(app.cumulativeOut), fmtBytes(app.cumulativeTotal), app.cumulativeTotal.toDouble()),
                        _NetMode.today || _NetMode.daily => (fmtBytes(app.todayIn), fmtBytes(app.todayOut), fmtBytes(app.todayTotal), app.todayTotal.toDouble()),
                        _NetMode.live => (fmtSpeed(app.downloadBps), fmtSpeed(app.uploadBps), fmtSpeed(app.liveTotalBps), app.liveTotalBps),
                      };
                      return Padding(
                        padding: const EdgeInsets.symmetric(vertical: 7),
                        child: Row(
                          children: [
                            Container(
                              width: 7,
                              height: 7,
                              decoration: BoxDecoration(
                                shape: BoxShape.circle,
                                color: app.isRunning ? StatsColors.green : StatsColors.muted,
                              ),
                            ),
                            const SizedBox(width: 11),
                            SizedBox(width: 185, child: Text(app.appName, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13))),
                            Expanded(child: UsageBar(ratio: v / maxVal, color: StatsColors.teal)),
                            const SizedBox(width: 12),
                            SizedBox(width: 90, child: Text(dl, textAlign: TextAlign.right, style: const TextStyle(fontSize: 12, color: StatsColors.muted))),
                            SizedBox(width: 90, child: Text(ul, textAlign: TextAlign.right, style: const TextStyle(fontSize: 12, color: StatsColors.muted))),
                            SizedBox(width: 96, child: Text(tot, textAlign: TextAlign.right, style: const TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600))),
                          ],
                        ),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _sensorsPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Sensors', 'Thermal State: ${s.sensors.thermalState}'),
        StatCard(
          child: s.sensors.readings.isEmpty
              ? const Text('No SMC sensors exposed on this hardware.', style: TextStyle(color: StatsColors.muted))
              : Column(
                  children: [
                    for (final r in s.sensors.readings)
                      _kvRow('${r.name} (${r.category})', '${r.value.toStringAsFixed(1)} ${r.unit}'),
                  ],
                ),
        ),
      ],
    );
  }

  Widget _batteryPage(TelemetrySnapshot s) {
    if (!s.battery.present) {
      return ListView(
        children: [
          _header('Battery', 'Desktop / AC Power'),
          const StatCard(child: Text('No battery detected on this Mac.', style: TextStyle(color: StatsColors.muted))),
        ],
      );
    }
    return ListView(
      children: [
        _header('Battery', s.battery.state),
        Row(
          children: [
            StatCard(
              child: SizedBox(
                width: 190,
                child: Column(
                  children: [
                    RingGauge(
                      percent: s.battery.levelPct,
                      color: s.battery.levelPct < 20 ? StatsColors.coral : StatsColors.green,
                      size: 112,
                      strokeWidth: 9.5,
                    ),
                    const SizedBox(height: 10),
                    Text(s.battery.state, style: const TextStyle(color: StatsColors.muted)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: StatCard(
                child: Column(
                  children: [
                    _kvRow('Health', s.battery.healthPct == null ? 'N/A' : '${s.battery.healthPct!.toStringAsFixed(1)}%'),
                    _kvRow('Cycle Count', s.battery.cycleCount?.toString() ?? 'N/A'),
                    _kvRow('Temperature', s.battery.temperatureC == null ? 'N/A' : '${s.battery.temperatureC!.toStringAsFixed(1)}°C'),
                    _kvRow('Power Draw', s.battery.wattageW == null ? 'N/A' : '${s.battery.wattageW!.toStringAsFixed(1)} W'),
                    _kvRow('Voltage', s.battery.voltageV == null ? 'N/A' : '${s.battery.voltageV!.toStringAsFixed(2)} V'),
                    _kvRow('Time Remaining', s.battery.timeRemainingMins == null ? 'Calculating…' : fmtDuration(s.battery.timeRemainingMins! * 60)),
                  ],
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _bluetoothPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Bluetooth', 'Power: ${s.bluetooth.poweredOn ? 'On' : 'Off'}  •  ${s.bluetooth.connectedCount} connected'),
        StatCard(
          child: s.bluetooth.devices.isEmpty
              ? const Text('No paired Bluetooth devices reported.', style: TextStyle(color: StatsColors.muted))
              : Column(
                  children: [
                    for (final d in s.bluetooth.devices)
                      Padding(
                        padding: const EdgeInsets.symmetric(vertical: 7),
                        child: Row(
                          children: [
                            Icon(Icons.bluetooth_rounded, size: 16, color: d.connected ? StatsColors.blue : StatsColors.muted),
                            const SizedBox(width: 10),
                            Expanded(child: Text(d.name, style: const TextStyle(fontSize: 13))),
                            Text(d.deviceType, style: const TextStyle(fontSize: 11.5, color: StatsColors.muted)),
                            const SizedBox(width: 16),
                            Text(
                              d.batteryPct != null ? '${d.batteryPct}%' : (d.connected ? 'Connected' : 'Paired'),
                              style: const TextStyle(fontWeight: FontWeight.w600),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
        ),
      ],
    );
  }

  Widget _clockPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Clock & World Clocks', s.clock.localDate),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                s.clock.localTime,
                style: const TextStyle(fontSize: 44, fontWeight: FontWeight.w700, fontFeatures: [FontFeature.tabularFigures()]),
              ),
              Text('Local Time  •  ${s.clock.utcTime}', style: const TextStyle(color: StatsColors.muted)),
            ],
          ),
        ),
        const SizedBox(height: 14),
        Wrap(
          spacing: 12,
          runSpacing: 12,
          children: [
            for (final wc in s.clock.worldClocks)
              SizedBox(
                width: 280,
                child: StatCard(
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(wc.label, style: const TextStyle(fontWeight: FontWeight.w600)),
                          Text('${wc.date} • ${wc.offsetLabel}', style: const TextStyle(fontSize: 11, color: StatsColors.muted)),
                        ],
                      ),
                      Text(wc.time, style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w700, color: StatsColors.blue)),
                    ],
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }

  Widget _remotePage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Remote API', 'Local JSON telemetry server'),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Icon(Icons.circle, size: 10, color: s.remote.running ? StatsColors.green : StatsColors.muted),
                  const SizedBox(width: 8),
                  Text(s.remote.running ? 'RUNNING' : 'STOPPED', style: const TextStyle(fontWeight: FontWeight.w700)),
                ],
              ),
              const SizedBox(height: 10),
              SelectableText(s.remote.bindAddr, style: const TextStyle(fontFamily: 'monospace', fontSize: 14)),
              const SizedBox(height: 8),
              const Text('Toggle the local server inside the Rust menu bar app Settings.', style: TextStyle(color: StatsColors.muted, fontSize: 12)),
            ],
          ),
        ),
      ],
    );
  }

  Widget _settingsPage(TelemetrySnapshot s) {
    return ListView(
      children: [
        _header('Settings', 'Flutter frontend connected to the Rust stats backend'),
        StatCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('Refresh Interval', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 10),
              SegmentedButton<int>(
                segments: const [
                  ButtonSegment(value: 1, label: Text('1s')),
                  ButtonSegment(value: 2, label: Text('2s')),
                  ButtonSegment(value: 5, label: Text('5s')),
                  ButtonSegment(value: 10, label: Text('10s')),
                ],
                selected: {_refreshSecs},
                onSelectionChanged: (v) {
                  setState(() => _refreshSecs = v.first);
                  _restartTimer();
                },
              ),
              const SizedBox(height: 20),
              _kvRow('Backend Binary', '/opt/homebrew/bin/stats'),
              _kvRow('Data File', '~/Library/Application Support/Stats/net_usage.json'),
              _kvRow('Tracked Apps', '${s.net.apps.length}'),
              _kvRow('Saved Dates', '${s.net.availableDates.length}'),
            ],
          ),
        ),
      ],
    );
  }

  Widget _kvRow(String key, String value) => Padding(
        padding: const EdgeInsets.symmetric(vertical: 7),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Text(key, style: const TextStyle(color: StatsColors.muted, fontSize: 13)),
            Text(value, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13)),
          ],
        ),
      );
}

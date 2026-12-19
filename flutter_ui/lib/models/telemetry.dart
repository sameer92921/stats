// Data models mirroring the JSON emitted by the Rust `stats --json` backend.

class TelemetrySnapshot {
  final String timestamp;
  final CpuMetrics cpu;
  final GpuMetrics gpu;
  final RamMetrics ram;
  final DiskMetrics disk;
  final NetMetrics net;
  final SensorsMetrics sensors;
  final BatteryMetrics battery;
  final BluetoothMetrics bluetooth;
  final ClockMetrics clock;
  final RemoteStatus remote;
  final List<double> cpuHistory;
  final List<double> gpuHistory;
  final List<double> ramHistory;
  final List<double> netDownHistory;
  final List<double> netUpHistory;

  const TelemetrySnapshot({
    required this.timestamp,
    required this.cpu,
    required this.gpu,
    required this.ram,
    required this.disk,
    required this.net,
    required this.sensors,
    required this.battery,
    required this.bluetooth,
    required this.clock,
    required this.remote,
    required this.cpuHistory,
    required this.gpuHistory,
    required this.ramHistory,
    required this.netDownHistory,
    required this.netUpHistory,
  });

  factory TelemetrySnapshot.fromJson(Map<String, dynamic> j) => TelemetrySnapshot(
        timestamp: (j['timestamp'] ?? '') as String,
        cpu: CpuMetrics.fromJson((j['cpu'] ?? {}) as Map<String, dynamic>),
        gpu: GpuMetrics.fromJson((j['gpu'] ?? {}) as Map<String, dynamic>),
        ram: RamMetrics.fromJson((j['ram'] ?? {}) as Map<String, dynamic>),
        disk: DiskMetrics.fromJson((j['disk'] ?? {}) as Map<String, dynamic>),
        net: NetMetrics.fromJson((j['net'] ?? {}) as Map<String, dynamic>),
        sensors: SensorsMetrics.fromJson((j['sensors'] ?? {}) as Map<String, dynamic>),
        battery: BatteryMetrics.fromJson((j['battery'] ?? {}) as Map<String, dynamic>),
        bluetooth: BluetoothMetrics.fromJson((j['bluetooth'] ?? {}) as Map<String, dynamic>),
        clock: ClockMetrics.fromJson((j['clock'] ?? {}) as Map<String, dynamic>),
        remote: RemoteStatus.fromJson((j['remote'] ?? {}) as Map<String, dynamic>),
        cpuHistory: _toDoubleList(j['cpu_history']),
        gpuHistory: _toDoubleList(j['gpu_history']),
        ramHistory: _toDoubleList(j['ram_history']),
        netDownHistory: _toDoubleList(j['net_down_history']),
        netUpHistory: _toDoubleList(j['net_up_history']),
      );

  static List<double> _toDoubleList(dynamic v) =>
      v is List ? v.map((e) => (e as num).toDouble()).toList() : const [];
}

class CpuProcess {
  final int pid;
  final String name;
  final double usagePct;
  const CpuProcess({required this.pid, required this.name, required this.usagePct});
  factory CpuProcess.fromJson(Map<String, dynamic> j) => CpuProcess(
        pid: (j['pid'] ?? 0) as int,
        name: (j['name'] ?? '') as String,
        usagePct: (j['usage_pct'] as num? ?? 0).toDouble(),
      );
}

class CpuMetrics {
  final String model;
  final int logicalCores;
  final int physicalCores;
  final double totalPct;
  final double userPct;
  final double systemPct;
  final double idlePct;
  final List<double> perCorePct;
  final List<double> loadAvg;
  final int uptimeSecs;
  final List<CpuProcess> topProcesses;

  const CpuMetrics({
    required this.model,
    required this.logicalCores,
    required this.physicalCores,
    required this.totalPct,
    required this.userPct,
    required this.systemPct,
    required this.idlePct,
    required this.perCorePct,
    required this.loadAvg,
    required this.uptimeSecs,
    required this.topProcesses,
  });

  factory CpuMetrics.fromJson(Map<String, dynamic> j) => CpuMetrics(
        model: (j['model'] ?? 'Apple Silicon') as String,
        logicalCores: (j['logical_cores'] ?? 1) as int,
        physicalCores: (j['physical_cores'] ?? 1) as int,
        totalPct: (j['total_pct'] as num? ?? 0).toDouble(),
        userPct: (j['user_pct'] as num? ?? 0).toDouble(),
        systemPct: (j['system_pct'] as num? ?? 0).toDouble(),
        idlePct: (j['idle_pct'] as num? ?? 0).toDouble(),
        perCorePct: TelemetrySnapshot._toDoubleList(j['per_core_pct']),
        loadAvg: TelemetrySnapshot._toDoubleList(j['load_avg']),
        uptimeSecs: (j['uptime_secs'] ?? 0) as int,
        topProcesses: (j['top_processes'] as List? ?? const [])
            .map((e) => CpuProcess.fromJson(e as Map<String, dynamic>))
            .toList(),
      );
}

class GpuMetrics {
  final String name;
  final String vendor;
  final double utilizationPct;
  final double rendererPct;
  final double tilerPct;
  final int allocatedBytes;
  final int inUseBytes;
  final double? temperatureC;
  final int? cores;

  const GpuMetrics({
    required this.name,
    required this.vendor,
    required this.utilizationPct,
    required this.rendererPct,
    required this.tilerPct,
    required this.allocatedBytes,
    required this.inUseBytes,
    this.temperatureC,
    this.cores,
  });

  factory GpuMetrics.fromJson(Map<String, dynamic> j) => GpuMetrics(
        name: (j['name'] ?? 'GPU') as String,
        vendor: (j['vendor'] ?? 'Apple') as String,
        utilizationPct: (j['utilization_pct'] as num? ?? 0).toDouble(),
        rendererPct: (j['renderer_pct'] as num? ?? 0).toDouble(),
        tilerPct: (j['tiler_pct'] as num? ?? 0).toDouble(),
        allocatedBytes: (j['allocated_bytes'] ?? 0) as int,
        inUseBytes: (j['in_use_bytes'] ?? 0) as int,
        temperatureC: (j['temperature_c'] as num?)?.toDouble(),
        cores: j['cores'] as int?,
      );
}

class RamProcess {
  final int pid;
  final String name;
  final int bytes;
  const RamProcess({required this.pid, required this.name, required this.bytes});
  factory RamProcess.fromJson(Map<String, dynamic> j) => RamProcess(
        pid: (j['pid'] ?? 0) as int,
        name: (j['name'] ?? '') as String,
        bytes: (j['bytes'] ?? 0) as int,
      );
}

class RamMetrics {
  final int totalBytes;
  final int usedBytes;
  final int appBytes;
  final int wiredBytes;
  final int compressedBytes;
  final int freeBytes;
  final int cachedBytes;
  final double usedPct;
  final int swapTotalBytes;
  final int swapUsedBytes;
  final String pressureLevel;
  final List<RamProcess> topProcesses;

  const RamMetrics({
    required this.totalBytes,
    required this.usedBytes,
    required this.appBytes,
    required this.wiredBytes,
    required this.compressedBytes,
    required this.freeBytes,
    required this.cachedBytes,
    required this.usedPct,
    required this.swapTotalBytes,
    required this.swapUsedBytes,
    required this.pressureLevel,
    required this.topProcesses,
  });

  factory RamMetrics.fromJson(Map<String, dynamic> j) => RamMetrics(
        totalBytes: (j['total_bytes'] ?? 0) as int,
        usedBytes: (j['used_bytes'] ?? 0) as int,
        appBytes: (j['app_bytes'] ?? 0) as int,
        wiredBytes: (j['wired_bytes'] ?? 0) as int,
        compressedBytes: (j['compressed_bytes'] ?? 0) as int,
        freeBytes: (j['free_bytes'] ?? 0) as int,
        cachedBytes: (j['cached_bytes'] ?? 0) as int,
        usedPct: (j['used_pct'] as num? ?? 0).toDouble(),
        swapTotalBytes: (j['swap_total_bytes'] ?? 0) as int,
        swapUsedBytes: (j['swap_used_bytes'] ?? 0) as int,
        pressureLevel: (j['pressure_level'] ?? 'Normal') as String,
        topProcesses: (j['top_processes'] as List? ?? const [])
            .map((e) => RamProcess.fromJson(e as Map<String, dynamic>))
            .toList(),
      );
}

class DiskVolume {
  final String name;
  final String mountPoint;
  final int totalBytes;
  final int freeBytes;
  final int usedBytes;
  final double usedPct;
  const DiskVolume({
    required this.name,
    required this.mountPoint,
    required this.totalBytes,
    required this.freeBytes,
    required this.usedBytes,
    required this.usedPct,
  });
  factory DiskVolume.fromJson(Map<String, dynamic> j) => DiskVolume(
        name: (j['name'] ?? '') as String,
        mountPoint: (j['mount_point'] ?? '') as String,
        totalBytes: (j['total_bytes'] ?? 0) as int,
        freeBytes: (j['free_bytes'] ?? 0) as int,
        usedBytes: (j['used_bytes'] ?? 0) as int,
        usedPct: (j['used_pct'] as num? ?? 0).toDouble(),
      );
}

class DiskMetrics {
  final List<DiskVolume> volumes;
  final double readBps;
  final double writeBps;
  final double primaryUsedPct;
  final int primaryFreeBytes;
  final int primaryTotalBytes;
  const DiskMetrics({
    required this.volumes,
    required this.readBps,
    required this.writeBps,
    required this.primaryUsedPct,
    required this.primaryFreeBytes,
    required this.primaryTotalBytes,
  });
  factory DiskMetrics.fromJson(Map<String, dynamic> j) => DiskMetrics(
        volumes: (j['volumes'] as List? ?? const [])
            .map((e) => DiskVolume.fromJson(e as Map<String, dynamic>))
            .toList(),
        readBps: (j['read_bps'] as num? ?? 0).toDouble(),
        writeBps: (j['write_bps'] as num? ?? 0).toDouble(),
        primaryUsedPct: (j['primary_used_pct'] as num? ?? 0).toDouble(),
        primaryFreeBytes: (j['primary_free_bytes'] ?? 0) as int,
        primaryTotalBytes: (j['primary_total_bytes'] ?? 0) as int,
      );
}

class AppNetUsage {
  final String appName;
  final double downloadBps;
  final double uploadBps;
  final int todayIn;
  final int todayOut;
  final int cumulativeIn;
  final int cumulativeOut;
  final bool isRunning;

  const AppNetUsage({
    required this.appName,
    required this.downloadBps,
    required this.uploadBps,
    required this.todayIn,
    required this.todayOut,
    required this.cumulativeIn,
    required this.cumulativeOut,
    required this.isRunning,
  });

  int get todayTotal => todayIn + todayOut;
  int get cumulativeTotal => cumulativeIn + cumulativeOut;
  double get liveTotalBps => downloadBps + uploadBps;

  factory AppNetUsage.fromJson(Map<String, dynamic> j) => AppNetUsage(
        appName: (j['app_name'] ?? '') as String,
        downloadBps: (j['download_bps'] as num? ?? 0).toDouble(),
        uploadBps: (j['upload_bps'] as num? ?? 0).toDouble(),
        todayIn: (j['today_in'] ?? 0) as int,
        todayOut: (j['today_out'] ?? 0) as int,
        cumulativeIn: (j['cumulative_in'] ?? 0) as int,
        cumulativeOut: (j['cumulative_out'] ?? 0) as int,
        isRunning: (j['is_running'] ?? false) as bool,
      );
}

class NetMetrics {
  final String interfaceName;
  final String localIp;
  final double downloadBps;
  final double uploadBps;
  final String todayDate;
  final int todayTotalIn;
  final int todayTotalOut;
  final int cumulativeTotalIn;
  final int cumulativeTotalOut;
  final String resetAt;
  final List<String> availableDates;
  final List<AppNetUsage> apps;
  final Map<String, List<AppNetUsage>> dailyByDate;

  const NetMetrics({
    required this.interfaceName,
    required this.localIp,
    required this.downloadBps,
    required this.uploadBps,
    required this.todayDate,
    required this.todayTotalIn,
    required this.todayTotalOut,
    required this.cumulativeTotalIn,
    required this.cumulativeTotalOut,
    required this.resetAt,
    required this.availableDates,
    required this.apps,
    required this.dailyByDate,
  });

  int get todayTotal => todayTotalIn + todayTotalOut;
  int get cumulativeTotal => cumulativeTotalIn + cumulativeTotalOut;

  factory NetMetrics.fromJson(Map<String, dynamic> j) {
    final rawDaily = (j['daily_by_date'] as Map<String, dynamic>?) ?? const {};
    final daily = rawDaily.map(
      (k, v) => MapEntry(
        k,
        (v as List).map((e) => AppNetUsage.fromJson(e as Map<String, dynamic>)).toList(),
      ),
    );
    return NetMetrics(
      interfaceName: (j['interface'] ?? 'en0') as String,
      localIp: (j['local_ip'] ?? 'Offline') as String,
      downloadBps: (j['download_bps'] as num? ?? 0).toDouble(),
      uploadBps: (j['upload_bps'] as num? ?? 0).toDouble(),
      todayDate: (j['today_date'] ?? '') as String,
      todayTotalIn: (j['today_total_in'] ?? 0) as int,
      todayTotalOut: (j['today_total_out'] ?? 0) as int,
      cumulativeTotalIn: (j['cumulative_total_in'] ?? 0) as int,
      cumulativeTotalOut: (j['cumulative_total_out'] ?? 0) as int,
      resetAt: (j['reset_at'] ?? '') as String,
      availableDates: (j['available_dates'] as List? ?? const []).map((e) => '$e').toList(),
      apps: (j['apps'] as List? ?? const [])
          .map((e) => AppNetUsage.fromJson(e as Map<String, dynamic>))
          .toList(),
      dailyByDate: daily,
    );
  }
}

class SensorReading {
  final String name;
  final double value;
  final String unit;
  final String category;
  const SensorReading({
    required this.name,
    required this.value,
    required this.unit,
    required this.category,
  });
  factory SensorReading.fromJson(Map<String, dynamic> j) => SensorReading(
        name: (j['name'] ?? '') as String,
        value: (j['value'] as num? ?? 0).toDouble(),
        unit: (j['unit'] ?? '') as String,
        category: (j['category'] ?? '') as String,
      );
}

class SensorsMetrics {
  final List<SensorReading> readings;
  final double? maxTempC;
  final String thermalState;
  const SensorsMetrics({
    required this.readings,
    this.maxTempC,
    required this.thermalState,
  });
  factory SensorsMetrics.fromJson(Map<String, dynamic> j) => SensorsMetrics(
        readings: (j['readings'] as List? ?? const [])
            .map((e) => SensorReading.fromJson(e as Map<String, dynamic>))
            .toList(),
        maxTempC: (j['max_temp_c'] as num?)?.toDouble(),
        thermalState: (j['thermal_state'] ?? 'Nominal') as String,
      );
}

class BatteryMetrics {
  final bool present;
  final double levelPct;
  final bool isCharging;
  final bool onAcPower;
  final String state;
  final int? timeRemainingMins;
  final int? cycleCount;
  final double? healthPct;
  final double? temperatureC;
  final double? voltageV;
  final double? wattageW;
  const BatteryMetrics({
    required this.present,
    required this.levelPct,
    required this.isCharging,
    required this.onAcPower,
    required this.state,
    this.timeRemainingMins,
    this.cycleCount,
    this.healthPct,
    this.temperatureC,
    this.voltageV,
    this.wattageW,
  });
  factory BatteryMetrics.fromJson(Map<String, dynamic> j) => BatteryMetrics(
        present: (j['present'] ?? false) as bool,
        levelPct: (j['level_pct'] as num? ?? 0).toDouble(),
        isCharging: (j['is_charging'] ?? false) as bool,
        onAcPower: (j['on_ac_power'] ?? false) as bool,
        state: (j['state'] ?? 'Unknown') as String,
        timeRemainingMins: j['time_remaining_mins'] as int?,
        cycleCount: j['cycle_count'] as int?,
        healthPct: (j['health_pct'] as num?)?.toDouble(),
        temperatureC: (j['temperature_c'] as num?)?.toDouble(),
        voltageV: (j['voltage_v'] as num?)?.toDouble(),
        wattageW: (j['wattage_w'] as num?)?.toDouble(),
      );
}

class BluetoothDevice {
  final String name;
  final String address;
  final String deviceType;
  final int? batteryPct;
  final bool connected;
  const BluetoothDevice({
    required this.name,
    required this.address,
    required this.deviceType,
    this.batteryPct,
    required this.connected,
  });
  factory BluetoothDevice.fromJson(Map<String, dynamic> j) => BluetoothDevice(
        name: (j['name'] ?? '') as String,
        address: (j['address'] ?? '') as String,
        deviceType: (j['device_type'] ?? 'Device') as String,
        batteryPct: j['battery_pct'] as int?,
        connected: (j['connected'] ?? false) as bool,
      );
}

class BluetoothMetrics {
  final bool poweredOn;
  final List<BluetoothDevice> devices;
  final int connectedCount;
  const BluetoothMetrics({
    required this.poweredOn,
    required this.devices,
    required this.connectedCount,
  });
  factory BluetoothMetrics.fromJson(Map<String, dynamic> j) => BluetoothMetrics(
        poweredOn: (j['powered_on'] ?? false) as bool,
        devices: (j['devices'] as List? ?? const [])
            .map((e) => BluetoothDevice.fromJson(e as Map<String, dynamic>))
            .toList(),
        connectedCount: (j['connected_count'] ?? 0) as int,
      );
}

class WorldClockTime {
  final String label;
  final String time;
  final String date;
  final String offsetLabel;
  const WorldClockTime({
    required this.label,
    required this.time,
    required this.date,
    required this.offsetLabel,
  });
  factory WorldClockTime.fromJson(Map<String, dynamic> j) => WorldClockTime(
        label: (j['label'] ?? '') as String,
        time: (j['time'] ?? '') as String,
        date: (j['date'] ?? '') as String,
        offsetLabel: (j['offset_label'] ?? '') as String,
      );
}

class ClockMetrics {
  final String localTime;
  final String localDate;
  final String utcTime;
  final List<WorldClockTime> worldClocks;
  const ClockMetrics({
    required this.localTime,
    required this.localDate,
    required this.utcTime,
    required this.worldClocks,
  });
  factory ClockMetrics.fromJson(Map<String, dynamic> j) => ClockMetrics(
        localTime: (j['local_time'] ?? '') as String,
        localDate: (j['local_date'] ?? '') as String,
        utcTime: (j['utc_time'] ?? '') as String,
        worldClocks: (j['world_clocks'] as List? ?? const [])
            .map((e) => WorldClockTime.fromJson(e as Map<String, dynamic>))
            .toList(),
      );
}

class RemoteStatus {
  final bool running;
  final String bindAddr;
  final int port;
  const RemoteStatus({required this.running, required this.bindAddr, required this.port});
  factory RemoteStatus.fromJson(Map<String, dynamic> j) => RemoteStatus(
        running: (j['running'] ?? false) as bool,
        bindAddr: (j['bind_addr'] ?? '') as String,
        port: (j['port'] ?? 42069) as int,
      );
}

// Formatting helpers
String fmtBytes(int bytes) {
  const kb = 1024.0;
  const mb = kb * 1024;
  const gb = mb * 1024;
  const tb = gb * 1024;
  final b = bytes.toDouble();
  if (b >= tb) return '${(b / tb).toStringAsFixed(2)} TB';
  if (b >= gb) return '${(b / gb).toStringAsFixed(2)} GB';
  if (b >= mb) return '${(b / mb).toStringAsFixed(1)} MB';
  if (b >= kb) return '${(b / kb).toStringAsFixed(0)} KB';
  return '$bytes B';
}

String fmtSpeed(double bps) {
  final v = bps < 0 ? 0.0 : bps;
  const kb = 1024.0;
  const mb = kb * 1024;
  const gb = mb * 1024;
  if (v >= gb) return '${(v / gb).toStringAsFixed(2)} GB/s';
  if (v >= mb) return '${(v / mb).toStringAsFixed(1)} MB/s';
  if (v >= kb) return '${(v / kb).toStringAsFixed(0)} KB/s';
  return '${v.toStringAsFixed(0)} B/s';
}

String fmtDuration(int secs) {
  final d = secs ~/ 86400;
  final h = (secs % 86400) ~/ 3600;
  final m = (secs % 3600) ~/ 60;
  if (d > 0) return '${d}d ${h}h ${m}m';
  if (h > 0) return '${h}h ${m}m';
  return '${m}m';
}

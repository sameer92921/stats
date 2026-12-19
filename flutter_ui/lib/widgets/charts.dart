import 'dart:math' as math;
import 'package:flutter/material.dart';

class StatsColors {
  static const bg = Color(0xFF101218);
  static const sidebar = Color(0xFF14171F);
  static const card = Color(0xFF1B1F29);
  static const border = Color(0xFF282E3D);
  static const text = Color(0xFFF0F3F9);
  static const muted = Color(0xFF8C95A8);
  static const blue = Color(0xFF4DA3FF);
  static const teal = Color(0xFF2DD4BF);
  static const green = Color(0xFF3FD67A);
  static const purple = Color(0xFFA77BFF);
  static const amber = Color(0xFFFFB83D);
  static const coral = Color(0xFFFF6B6B);
}

class StatCard extends StatelessWidget {
  final Widget child;
  final EdgeInsetsGeometry padding;
  const StatCard({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(16),
  });

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: padding,
      decoration: BoxDecoration(
        color: StatsColors.card,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: StatsColors.border, width: 1),
      ),
      child: child,
    );
  }
}

class RingGauge extends StatelessWidget {
  final double percent;
  final Color color;
  final double size;
  final double strokeWidth;
  final String? centerLabel;

  const RingGauge({
    super.key,
    required this.percent,
    required this.color,
    this.size = 76,
    this.strokeWidth = 7.5,
    this.centerLabel,
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: size,
      height: size,
      child: CustomPaint(
        painter: _RingPainter(
          ratio: (percent / 100).clamp(0.0, 1.0),
          color: color,
          strokeWidth: strokeWidth,
        ),
        child: Center(
          child: Text(
            centerLabel ?? '${percent.round()}%',
            style: TextStyle(
              color: StatsColors.text,
              fontSize: size * 0.22,
              fontWeight: FontWeight.w700,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ),
      ),
    );
  }
}

class _RingPainter extends CustomPainter {
  final double ratio;
  final Color color;
  final double strokeWidth;
  _RingPainter({required this.ratio, required this.color, required this.strokeWidth});

  @override
  void paint(Canvas canvas, Size size) {
    final center = Offset(size.width / 2, size.height / 2);
    final radius = (math.min(size.width, size.height) - strokeWidth) / 2;

    final trackPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.08)
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth;
    canvas.drawCircle(center, radius, trackPaint);

    if (ratio > 0.005) {
      final fgPaint = Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = strokeWidth
        ..strokeCap = StrokeCap.round;
      canvas.drawArc(
        Rect.fromCircle(center: center, radius: radius),
        -math.pi / 2,
        2 * math.pi * ratio,
        false,
        fgPaint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _RingPainter old) =>
      old.ratio != ratio || old.color != color || old.strokeWidth != strokeWidth;
}

class AreaChart extends StatelessWidget {
  final List<double> values;
  final List<double>? secondaryValues;
  final double maxVal;
  final Color color;
  final Color? secondaryColor;
  final double height;

  const AreaChart({
    super.key,
    required this.values,
    required this.maxVal,
    required this.color,
    this.secondaryValues,
    this.secondaryColor,
    this.height = 88,
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: height,
      width: double.infinity,
      child: CustomPaint(
        painter: _AreaPainter(
          values: values,
          secondaryValues: secondaryValues,
          maxVal: maxVal,
          color: color,
          secondaryColor: secondaryColor,
        ),
      ),
    );
  }
}

class _AreaPainter extends CustomPainter {
  final List<double> values;
  final List<double>? secondaryValues;
  final double maxVal;
  final Color color;
  final Color? secondaryColor;

  _AreaPainter({
    required this.values,
    required this.maxVal,
    required this.color,
    this.secondaryValues,
    this.secondaryColor,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final gridPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.05)
      ..strokeWidth = 1;
    for (int i = 0; i <= 2; i++) {
      final y = size.height * (i / 2);
      canvas.drawLine(Offset(0, y), Offset(size.width, y), gridPaint);
    }

    _drawSeries(canvas, size, values, color, 0.24);
    if (secondaryValues != null && secondaryColor != null) {
      _drawSeries(canvas, size, secondaryValues!, secondaryColor!, 0.14);
    }
  }

  void _drawSeries(Canvas canvas, Size size, List<double> data, Color col, double fillAlpha) {
    if (data.length < 2) return;
    final cap = maxVal <= 0 ? 1.0 : maxVal;
    final step = size.width / (data.length - 1);

    final line = Path();
    final area = Path()..moveTo(0, size.height);
    for (int i = 0; i < data.length; i++) {
      final x = i * step;
      final norm = (data[i] / cap).clamp(0.0, 1.0);
      final y = size.height - norm * (size.height - 4) - 2;
      if (i == 0) {
        line.moveTo(x, y);
      } else {
        line.lineTo(x, y);
      }
      area.lineTo(x, y);
    }
    area
      ..lineTo(size.width, size.height)
      ..close();

    final fillPaint = Paint()
      ..shader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [col.withValues(alpha: fillAlpha), col.withValues(alpha: 0.0)],
      ).createShader(Offset.zero & size);
    canvas.drawPath(area, fillPaint);

    final strokePaint = Paint()
      ..color = col
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.0
      ..strokeJoin = StrokeJoin.round;
    canvas.drawPath(line, strokePaint);
  }

  @override
  bool shouldRepaint(covariant _AreaPainter old) => true;
}

class UsageBar extends StatelessWidget {
  final double ratio;
  final Color color;
  final double height;
  const UsageBar({super.key, required this.ratio, required this.color, this.height = 7});

  @override
  Widget build(BuildContext context) {
    return ClipRRect(
      borderRadius: BorderRadius.circular(height / 2),
      child: SizedBox(
        height: height,
        child: Stack(
          fit: StackFit.expand,
          children: [
            Container(color: Colors.white.withValues(alpha: 0.08)),
            FractionallySizedBox(
              alignment: Alignment.centerLeft,
              widthFactor: ratio.clamp(0.0, 1.0),
              child: Container(color: color),
            ),
          ],
        ),
      ),
    );
  }
}

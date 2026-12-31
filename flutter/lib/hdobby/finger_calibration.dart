import 'package:flutter/material.dart';
import 'package:flutter/gestures.dart' show PointerDeviceKind;

Offset readFingerCorrection(String value) {
  final fields = value.split(',');
  if (fields.length != 2) return Offset.zero;
  final point = Offset(double.tryParse(fields.first) ?? double.nan,
      double.tryParse(fields.last) ?? double.nan);
  return point.isFinite && point.distance <= 12 ? point : Offset.zero;
}

Offset? fingerCorrection(List<Offset> errors) {
  if (errors.length != 5) return null;
  double median(Iterable<double> values) => (values.toList()..sort())[2];
  final shift =
      Offset(median(errors.map((e) => e.dx)), median(errors.map((e) => e.dy)));
  if (!shift.isFinite ||
      shift.distance > 12 ||
      errors.where((e) => (e - shift).distance <= 10).length < 4) {
    return null;
  }
  return shift;
}

class FingerCalibration extends StatefulWidget {
  const FingerCalibration({super.key});

  @override
  State<FingerCalibration> createState() => _FingerCalibrationState();
}

class _FingerCalibrationState extends State<FingerCalibration> {
  static const targets = [
    Alignment(-.72, -.62),
    Alignment(.72, .62),
    Alignment.center,
    Alignment(.72, -.62),
    Alignment(-.72, .62),
  ];
  final errors = <Offset>[];
  Offset? down;
  bool retry = false;

  @override
  Widget build(BuildContext context) {
    final ko = Localizations.localeOf(context).languageCode == 'ko';
    final done = errors.length == targets.length;
    return Material(
      color: const Color(0xff14181f),
      child: SafeArea(
          child: Column(children: [
        Row(children: [
          IconButton(
              icon: const Icon(Icons.close, color: Colors.white),
              onPressed: () => Navigator.pop(context)),
          Expanded(
              child: Text(
                  retry
                      ? (ko ? '다시 시도해 주세요' : 'Try again')
                      : done
                          ? (ko ? '터치 보정 완료' : 'Calibration complete')
                          : (ko
                              ? '손가락으로 십자 중앙을 누르세요'
                              : 'Tap each center with a finger'),
                  textAlign: TextAlign.center,
                  style: const TextStyle(color: Colors.white))),
          TextButton(
              onPressed: () => Navigator.pop(context, Offset.zero),
              child: Text(ko ? '초기화' : 'Reset',
                  style: const TextStyle(color: Colors.white))),
        ]),
        Expanded(
            child: done
                ? Center(
                    child: FilledButton(
                    onPressed: () =>
                        Navigator.pop(context, fingerCorrection(errors)),
                    child: Text(ko ? '보정 적용' : 'Apply correction'),
                  ))
                : LayoutBuilder(builder: (context, constraints) {
                    final center =
                        targets[errors.length].alongSize(constraints.biggest);
                    return GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTapDown: (d) => down = d.kind == PointerDeviceKind.touch
                          ? d.localPosition
                          : null,
                      onTapUp: (d) {
                        final tap = down;
                        if (tap == null || (center - tap).distance > 32) return;
                        setState(() {
                          retry = false;
                          errors.add(center - tap);
                          if (errors.length == targets.length &&
                              fingerCorrection(errors) == null) {
                            errors.clear();
                            retry = true;
                          }
                        });
                      },
                      child: Stack(children: [
                        Positioned(
                            left: center.dx - 24,
                            top: center.dy - 24,
                            child: const Icon(Icons.gps_fixed,
                                color: Color(0xff77e5ff), size: 48)),
                        Align(
                            alignment: Alignment.bottomCenter,
                            child: Text('${errors.length + 1} / 5',
                                style: const TextStyle(color: Colors.white))),
                      ]),
                    );
                  })),
      ])),
    );
  }
}

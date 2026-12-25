import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:hdobby_input/hdobby_input.dart';

import '../common.dart';
import '../models/platform_model.dart';
import 'host_setup.dart';

class HdobbyDirectPairingButton extends StatelessWidget {
  const HdobbyDirectPairingButton({super.key, this.initialPeer = ''});
  final String initialPeer;

  @override
  Widget build(BuildContext context) {
    if (isWeb) return const SizedBox.shrink();
    final language = hdobbyLanguage(context);
    final korean = language.split(RegExp('[-_]')).first == 'ko';
    final setup = HdobbyHostSetup(korean);
    return FilledButton.icon(
      style: FilledButton.styleFrom(
        minimumSize: const Size(0, 48),
        padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      ),
      icon: const Icon(Icons.lock_outline),
      label: Text(korean ? '직접 연결 준비' : 'Prepare direct connection'),
      onPressed: () => showDialog<void>(
        context: context,
        barrierDismissible: false,
        builder: (dialogContext) => HdobbyDirectPairing(
          canHost: !isIOS && !bind.isOutgoingOnly(),
          languageCode: language,
          initialPeer: initialPeer,
          hostSettings: isWindows && bind.mainIsInstalled()
              ? HdobbyRdpHostSetting(
                  korean: korean,
                  read: () => bind.mainIsShareRdp(),
                  write: (enabled) => bind.mainSetShareRdp(enable: enabled),
                )
              : null,
          onPrepare: () => bind.mainPrepareDirectTlsIdentity(),
          onPrepareHost: setup.prepare,
          onCheckHost: setup.check,
          onResolveHost: setup.resolve,
          onStopHost: setup.stop,
          onConnect: (peer) async {
            Navigator.of(dialogContext).pop();
            await connect(context, peer);
          },
          onInspect: (code) => bind.mainInspectDirectTlsPairing(code: code),
          onReadPrevious: (peer) => bind.mainGetDirectTlsPairing(peer: peer),
          onSave: (peer, code, previous) => bind.mainSaveDirectTlsPairing(
              peer: peer, code: code, previous: previous),
          onClose: () => Navigator.of(dialogContext).pop(),
        ),
      ),
    );
  }
}

class PqPairingButton extends StatelessWidget {
  const PqPairingButton({super.key});

  @override
  Widget build(BuildContext context) {
    if (isWeb) return const SizedBox.shrink();
    final ko = hdobbyLanguage(context).startsWith('ko');
    final title = ko ? '기기 지문 등록 (PQ)' : 'PQ pairing';
    return TextButton.icon(
      icon: const Icon(Icons.fingerprint),
      label: Text(title),
      onPressed: () => showDialog<void>(
        context: context,
        builder: (_) => _PairingDialog(ko: ko, title: title),
      ),
    );
  }
}

class _PairingDialog extends StatefulWidget {
  final bool ko;
  final String title;
  const _PairingDialog({required this.ko, required this.title});

  @override
  State<_PairingDialog> createState() => _PairingDialogState();
}

class _PairingDialogState extends State<_PairingDialog> {
  final peer = TextEditingController();
  final pin = TextEditingController();
  final other = TextEditingController();
  bool authorize = false;
  late final controller = bind.mainControllerPqFingerprint();
  bool checked = false;
  bool busy = false;
  String? status;
  late final host = bind.mainHostPqFingerprint();

  @override
  void dispose() {
    peer.dispose();
    pin.dispose();
    other.dispose();
    super.dispose();
  }

  Future<void> save() async {
    setState(() => busy = true);
    try {
      final inbound = other.text.trim().isEmpty ? pin.text.trim() : other.text.trim();
      await bind.mainPairPqHost(peer: peer.text.trim(), fingerprint: pin.text.trim(),
          controller: authorize ? inbound : '');
      if (mounted) setState(() => status = widget.ko ? '등록했습니다.' : 'Paired.');
    } catch (e) {
      if (mounted) setState(() => status = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ko = widget.ko;
    void reset(String _) => setState(() { checked = false; status = null; });
    return AlertDialog(
      title: Text(widget.title),
      content: SizedBox(width: 420, child: SingleChildScrollView(child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          FutureBuilder<String>(future: controller, builder: (_, snap) {
            final value = snap.data;
            if (value == null) return Text(snap.error?.toString() ?? '…');
            return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(ko ? '이 기기의 접속자 지문' : 'This controller’s fingerprint'),
              SelectableText(value),
            ]);
          }),
          if (!isIOS && !bind.isOutgoingOnly()) ...[
            Text(ko ? '이 기기의 호스트 지문' : 'This host’s fingerprint'),
            FutureBuilder<String>(future: host, builder: (_, snap) {
              final value = snap.data;
              if (value == null) return Text(snap.error?.toString() ?? '…');
              return Row(children: [
                Expanded(child: SelectableText(value)),
                IconButton(icon: const Icon(Icons.copy), tooltip: ko ? '복사' : 'Copy',
                    onPressed: () => Clipboard.setData(ClipboardData(text: value))),
              ]);
            }),
            const Divider(),
          ],
          Text(ko ? '상대 기기 화면에서 지문을 확인하세요. 서버에서 받은 값은 사용하지 마세요. 직접 IP는 인증서도 등록하세요.'
              : 'Check the fingerprint on the host itself. Never use one supplied by the server. Direct IP also requires certificate pairing.'),
          TextField(controller: peer, enabled: !busy, onChanged: reset,
              decoration: InputDecoration(labelText: ko ? '접속할 ID 또는 주소 (포트 포함)' : 'Peer ID or exact address with port')),
          TextField(controller: pin, enabled: !busy, onChanged: reset, maxLines: 3,
              decoration: InputDecoration(labelText: ko ? '상대 기기 지문 64자리' : 'Host fingerprint (64 hex digits)')),
          if (!isIOS && !bind.isOutgoingOnly()) ...[
            CheckboxListTile(contentPadding: EdgeInsets.zero, value: authorize,
                title: Text(ko ? '상대 기기에서 이 기기로 접속 허용' : 'Allow this peer to connect here'),
                onChanged: busy ? null : (v) => setState(() { authorize = v == true; checked = false; status = null; })),
            if (authorize) TextField(controller: other, enabled: !busy, onChanged: reset, maxLines: 3,
                decoration: InputDecoration(labelText: ko ? '상대 접속자 지문 (같으면 비우기)' : 'Controller fingerprint if different')),
          ],
          CheckboxListTile(contentPadding: EdgeInsets.zero, value: checked,
              title: Text(ko ? '상대 기기에서 직접 확인했습니다' : 'Verified on the host'),
              onChanged: busy ? null : (v) => setState(() => checked = v == true)),
          if (status != null) Text(status!),
        ],
      ))),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(ko ? '닫기' : 'Close')),
        FilledButton(onPressed: checked && !busy ? save : null, child: Text(ko ? '등록' : 'Pair')),
      ],
    );
  }
}

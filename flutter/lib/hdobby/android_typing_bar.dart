import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'keyboard_viewport.dart';

const remoteNavColor = Color(0xFF14181F);
const remoteNavStyle = SystemUiOverlayStyle(
  systemNavigationBarColor: remoteNavColor,
  systemNavigationBarDividerColor: remoteNavColor,
  systemNavigationBarIconBrightness: Brightness.light,
  systemNavigationBarContrastEnforced: true,
);

class AndroidTypingBar extends StatelessWidget {
  const AndroidTypingBar({
    super.key,
    required this.panel,
    required this.children,
    required this.onMenu,
    required this.onHide,
  });

  final String panel;
  final List<Widget> children;
  final VoidCallback onMenu;
  final VoidCallback onHide;

  @override
  Widget build(BuildContext context) {
    final labels = MaterialLocalizations.of(context);
    return ExcludeFocus(
      child: Material(
        color: remoteNavColor,
        child: SizedBox(
          height: shortcutHeight,
          child: Row(children: [
            Expanded(
              child: SingleChildScrollView(
                key: ValueKey(panel),
                scrollDirection: Axis.horizontal,
                child: Row(children: children),
              ),
            ),
            const VerticalDivider(width: 1, color: Colors.white38),
            IconButton(
              tooltip: labels.openAppDrawerTooltip,
              icon: const Icon(Icons.menu, color: Colors.white),
              onPressed: onMenu,
            ),
            IconButton(
              tooltip: labels.closeButtonTooltip,
              style: IconButton.styleFrom(
                backgroundColor: const Color(0xFF31518A),
                foregroundColor: Colors.white,
                shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(8)),
              ),
              icon: const Icon(Icons.keyboard_hide),
              onPressed: onHide,
            ),
          ]),
        ),
      ),
    );
  }
}

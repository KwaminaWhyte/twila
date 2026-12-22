import 'package:material_ui/material_ui.dart';

class Settings extends StatefulWidget {
  const Settings({super.key});

  @override
  State<Settings> createState() => _SettingsState();
}

class _SettingsState extends State<Settings> {
  static const bool _defaultNotifications = true;
  static const bool _defaultDarkMode = false;

  bool _notifications = _defaultNotifications;
  bool _darkMode = _defaultDarkMode;

  void _reset() {
    setState(() {
      _notifications = _defaultNotifications;
      _darkMode = _defaultDarkMode;
    });
  }

  @override
  Widget build(BuildContext context) {
    final summary =
        'Notifications ${_notifications ? 'on' : 'off'}, '
        'dark mode ${_darkMode ? 'on' : 'off'}';

    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SwitchListTile(
              title: const Text('Notifications'),
              value: _notifications,
              onChanged: (value) => setState(() => _notifications = value),
            ),
            SwitchListTile(
              title: const Text('Dark mode'),
              value: _darkMode,
              onChanged: (value) => setState(() => _darkMode = value),
            ),
            const SizedBox(height: 8),
            Text(summary),
            const SizedBox(height: 16),
            ElevatedButton(
              onPressed: _reset,
              child: const Text('Reset'),
            ),
          ],
        ),
      ),
    );
  }
}

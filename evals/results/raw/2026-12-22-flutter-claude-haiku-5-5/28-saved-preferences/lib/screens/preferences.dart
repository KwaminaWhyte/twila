import 'package:material_ui/material_ui.dart';
import 'package:savedpreferences/preferences_store.dart';

class Preferences extends StatefulWidget {
  const Preferences({super.key});

  @override
  State<Preferences> createState() => _PreferencesState();
}

class _PreferencesState extends State<Preferences> {
  Units _units = Units.metric;
  bool _sound = true;

  @override
  void initState() {
    super.initState();
    _loadSavedPreferences();
  }

  Future<void> _loadSavedPreferences() async {
    final units = await PreferencesStore.loadUnits();
    final sound = await PreferencesStore.loadSound();
    if (!mounted) return;
    setState(() {
      _units = units;
      _sound = sound;
    });
  }

  void _onUnitsChanged(Units? units) {
    if (units == null) return;
    setState(() => _units = units);
    PreferencesStore.saveUnits(units);
  }

  void _onSoundChanged(bool sound) {
    setState(() => _sound = sound);
    PreferencesStore.saveSound(sound);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Preferences')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Text('Units'),
                const SizedBox(width: 16),
                DropdownButton<Units>(
                  value: _units,
                  onChanged: _onUnitsChanged,
                  items: const [
                    DropdownMenuItem(
                      value: Units.metric,
                      child: Text('Metric'),
                    ),
                    DropdownMenuItem(
                      value: Units.imperial,
                      child: Text('Imperial'),
                    ),
                  ],
                ),
              ],
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Sound'),
              value: _sound,
              onChanged: _onSoundChanged,
            ),
            const SizedBox(height: 8),
            Text(
              _units == Units.metric
                  ? 'Distances in km'
                  : 'Distances in miles',
            ),
            Text(_sound ? 'Sound is on' : 'Sound is off'),
          ],
        ),
      ),
    );
  }
}

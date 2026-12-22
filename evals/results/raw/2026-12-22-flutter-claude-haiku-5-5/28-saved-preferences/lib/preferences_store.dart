import 'package:shared_preferences/shared_preferences.dart';

/// Unit system used for distances.
enum Units { metric, imperial }

/// Saves and loads user preferences on the device.
///
/// Values persist across app restarts. If nothing has been saved yet,
/// units default to [Units.metric] and sound defaults to on.
class PreferencesStore {
  PreferencesStore._();

  static const _unitsKey = 'units';
  static const _soundKey = 'sound';

  static Future<Units> loadUnits() async {
    final prefs = await SharedPreferences.getInstance();
    final name = prefs.getString(_unitsKey);
    return Units.values.firstWhere(
      (units) => units.name == name,
      orElse: () => Units.metric,
    );
  }

  static Future<void> saveUnits(Units units) async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_unitsKey, units.name);
  }

  static Future<bool> loadSound() async {
    final prefs = await SharedPreferences.getInstance();
    return prefs.getBool(_soundKey) ?? true;
  }

  static Future<void> saveSound(bool sound) async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_soundKey, sound);
  }
}

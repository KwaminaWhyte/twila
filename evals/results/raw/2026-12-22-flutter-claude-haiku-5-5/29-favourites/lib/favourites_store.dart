import 'package:shared_preferences/shared_preferences.dart';

const _favouritesKey = 'favourite_product_ids';

/// Loads the ids of favourited products saved on this device.
Future<Set<String>> loadFavouriteIds() async {
  final prefs = await SharedPreferences.getInstance();
  return (prefs.getStringList(_favouritesKey) ?? const <String>[]).toSet();
}

/// Saves the ids of favourited products on this device.
Future<void> saveFavouriteIds(Set<String> ids) async {
  final prefs = await SharedPreferences.getInstance();
  await prefs.setStringList(_favouritesKey, ids.toList());
}

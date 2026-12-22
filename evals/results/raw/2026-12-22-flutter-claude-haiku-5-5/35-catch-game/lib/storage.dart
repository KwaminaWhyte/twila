import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

const String _bestScoreKey = 'best_score';

/// Lets screens refresh themselves when they become visible again.
final RouteObserver<ModalRoute<void>> appRouteObserver =
    RouteObserver<ModalRoute<void>>();

/// The best score saved on the phone (0 if none yet).
Future<int> loadBestScore() async {
  final prefs = await SharedPreferences.getInstance();
  return prefs.getInt(_bestScoreKey) ?? 0;
}

/// Saves [score] as the best score.
Future<void> saveBestScore(int score) async {
  final prefs = await SharedPreferences.getInstance();
  await prefs.setInt(_bestScoreKey, score);
}

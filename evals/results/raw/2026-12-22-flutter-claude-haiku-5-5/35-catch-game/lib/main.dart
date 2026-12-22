import 'package:material_ui/material_ui.dart';

import 'screens/game_menu.dart';
import 'storage.dart';

void main() {
  runApp(const CatchApp());
}

class CatchApp extends StatelessWidget {
  const CatchApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Catch',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(seedColor: Colors.deepOrange),
      ),
      navigatorObservers: [appRouteObserver],
      home: const GameMenu(),
    );
  }
}

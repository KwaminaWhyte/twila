import 'package:material_ui/material_ui.dart';

import '../storage.dart';
import 'game_page.dart';

class GameMenu extends StatefulWidget {
  const GameMenu({super.key});

  @override
  State<GameMenu> createState() => _GameMenuState();
}

class _GameMenuState extends State<GameMenu> with RouteAware {
  int _best = 0;

  @override
  void initState() {
    super.initState();
    _refreshBest();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final route = ModalRoute.of(context);
    if (route != null) {
      appRouteObserver.subscribe(this, route);
    }
  }

  @override
  void dispose() {
    appRouteObserver.unsubscribe(this);
    super.dispose();
  }

  // Called when a screen above this one (the game or game over) is closed.
  @override
  void didPopNext() {
    _refreshBest();
  }

  Future<void> _refreshBest() async {
    final best = await loadBestScore();
    if (mounted) {
      setState(() => _best = best);
    }
  }

  void _play() {
    Navigator.of(context).push(
      MaterialPageRoute<void>(builder: (_) => const GamePage()),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              'Catch',
              style: Theme.of(context).textTheme.displayMedium?.copyWith(
                    fontWeight: FontWeight.bold,
                  ),
            ),
            const SizedBox(height: 16),
            Text(
              'Best: $_best',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 32),
            FilledButton(
              onPressed: _play,
              child: const Text('Play'),
            ),
          ],
        ),
      ),
    );
  }
}

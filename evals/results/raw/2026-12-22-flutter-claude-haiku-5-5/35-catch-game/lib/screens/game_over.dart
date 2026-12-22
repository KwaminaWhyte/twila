import 'package:material_ui/material_ui.dart';

import '../storage.dart';
import 'game_page.dart';

class GameOver extends StatefulWidget {
  const GameOver({super.key, required this.score});

  final int score;

  @override
  State<GameOver> createState() => _GameOverState();
}

class _GameOverState extends State<GameOver> {
  bool _newBest = false;

  @override
  void initState() {
    super.initState();
    _checkBest();
  }

  Future<void> _checkBest() async {
    final best = await loadBestScore();
    if (widget.score > best) {
      await saveBestScore(widget.score);
      if (mounted) {
        setState(() => _newBest = true);
      }
    }
  }

  void _playAgain() {
    Navigator.of(context).pushReplacement(
      MaterialPageRoute<void>(builder: (_) => const GamePage()),
    );
  }

  void _goToMenu() {
    Navigator.of(context).popUntil((route) => route.isFirst);
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    return Scaffold(
      body: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              'Score: ${widget.score}',
              style: textTheme.displaySmall?.copyWith(
                fontWeight: FontWeight.bold,
              ),
            ),
            if (_newBest) ...[
              const SizedBox(height: 8),
              Text(
                'New best!',
                style: textTheme.titleLarge?.copyWith(
                  color: Colors.orange,
                  fontWeight: FontWeight.bold,
                ),
              ),
            ],
            const SizedBox(height: 32),
            FilledButton(
              onPressed: _playAgain,
              child: const Text('Play again'),
            ),
            const SizedBox(height: 12),
            OutlinedButton(
              onPressed: _goToMenu,
              child: const Text('Menu'),
            ),
          ],
        ),
      ),
    );
  }
}

import 'dart:math';

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'game_over.dart';

const int _maxMisses = 3;

// Sizes are fractions of the play area so the game works on any screen.
const double _basketWidthFraction = 0.26;
const double _basketHeightFraction = 0.035;
const double _basketTopFraction = 0.88;
const double _fruitRadiusFraction = 0.045;

const List<Color> _fruitColors = [
  Colors.redAccent,
  Colors.orange,
  Colors.yellow,
  Colors.lightGreen,
  Colors.purpleAccent,
];

class _Fruit {
  _Fruit(this.x, this.y, this.color);

  final double x; // fraction of the width (0 = left edge)
  double y; // pixels from the top of the play area
  final Color color;
}

class GamePage extends StatefulWidget {
  const GamePage({super.key});

  @override
  State<GamePage> createState() => _GamePageState();
}

class _GamePageState extends State<GamePage>
    with SingleTickerProviderStateMixin {
  final Random _random = Random();
  late final Ticker _ticker = createTicker(_onTick);

  final List<_Fruit> _fruits = [];
  Size _size = Size.zero;
  Duration _lastElapsed = Duration.zero;
  double _elapsed = 0; // seconds since the game started
  double _spawnTimer = 0;
  double _basketX = 0.5; // centre of the basket, fraction of the width
  int _score = 0;
  int _misses = 0;
  bool _over = false;

  @override
  void initState() {
    super.initState();
    _ticker.start();
  }

  @override
  void dispose() {
    _ticker.dispose();
    super.dispose();
  }

  // Runs once per frame.
  void _onTick(Duration elapsed) {
    final dt = min(0.05, (elapsed - _lastElapsed).inMicroseconds / 1000000.0);
    _lastElapsed = elapsed;
    if (_over || _size.isEmpty) return;

    _update(dt);
    setState(() {});

    if (_misses >= _maxMisses) {
      _endGame();
    }
  }

  void _update(double dt) {
    final w = _size.width;
    final h = _size.height;
    final radius = w * _fruitRadiusFraction;
    final basketHalf = w * _basketWidthFraction / 2;
    final basketHeight = h * _basketHeightFraction;
    final basketTop = h * _basketTopFraction;

    _elapsed += dt;

    // Fruit falls a little faster as time goes on, and spawns more often.
    final fallSpeed = min(0.9, 0.3 + 0.012 * _elapsed) * h; // pixels/second
    final spawnEvery = max(0.4, 1.0 - 0.02 * _elapsed); // seconds
    _spawnTimer += dt;
    if (_spawnTimer >= spawnEvery) {
      _spawnTimer = 0;
      _fruits.add(_Fruit(
        0.08 + _random.nextDouble() * 0.84,
        -radius,
        _fruitColors[_random.nextInt(_fruitColors.length)],
      ));
    }

    for (final fruit in _fruits) {
      fruit.y += fallSpeed * dt;
    }

    final basketCentre = _basketX * w;
    _fruits.removeWhere((fruit) {
      final fruitX = fruit.x * w;
      final caught = fruit.y + radius >= basketTop &&
          fruit.y <= basketTop + basketHeight &&
          fruitX >= basketCentre - basketHalf - radius &&
          fruitX <= basketCentre + basketHalf + radius;
      if (caught) {
        _score++;
        return true;
      }
      if (fruit.y - radius > basketTop + basketHeight) {
        _misses++; // fell past the basket
        return true;
      }
      return false;
    });
  }

  void _moveBasketTo(double x) {
    if (_size.width <= 0) return;
    const half = _basketWidthFraction / 2;
    _basketX = max(half, min(1 - half, x / _size.width));
  }

  void _endGame() {
    _over = true;
    _ticker.stop();
    Navigator.of(context).pushReplacement(
      MaterialPageRoute<void>(builder: (_) => GameOver(score: _score)),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: const Color(0xFF1E2A38),
      body: LayoutBuilder(
        builder: (context, constraints) {
          _size = constraints.biggest;
          final w = _size.width;
          final h = _size.height;

          return GestureDetector(
            behavior: HitTestBehavior.opaque,
            onPanDown: (d) => _moveBasketTo(d.localPosition.dx),
            onPanUpdate: (d) => _moveBasketTo(d.localPosition.dx),
            child: Stack(
              children: [
                Positioned.fill(
                  child: CustomPaint(
                    painter: _GamePainter(
                      fruits: _fruits,
                      basketCentre: _basketX * w,
                      basketWidth: w * _basketWidthFraction,
                      basketTop: h * _basketTopFraction,
                      basketHeight: h * _basketHeightFraction,
                      fruitRadius: w * _fruitRadiusFraction,
                    ),
                  ),
                ),
                SafeArea(
                  child: Padding(
                    padding: const EdgeInsets.all(16),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        Text(
                          'Score: $_score',
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 22,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                        Text(
                          'Missed: $_misses / $_maxMisses',
                          style: const TextStyle(
                            color: Colors.white70,
                            fontSize: 16,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}

class _GamePainter extends CustomPainter {
  _GamePainter({
    required this.fruits,
    required this.basketCentre,
    required this.basketWidth,
    required this.basketTop,
    required this.basketHeight,
    required this.fruitRadius,
  });

  final List<_Fruit> fruits;
  final double basketCentre;
  final double basketWidth;
  final double basketTop;
  final double basketHeight;
  final double fruitRadius;

  @override
  void paint(Canvas canvas, Size size) {
    final basket = Rect.fromLTWH(
      basketCentre - basketWidth / 2,
      basketTop,
      basketWidth,
      basketHeight,
    );
    canvas.drawRRect(
      RRect.fromRectAndRadius(basket, Radius.circular(basketHeight / 2)),
      Paint()..color = const Color(0xFFC68642),
    );

    for (final fruit in fruits) {
      canvas.drawCircle(
        Offset(fruit.x * size.width, fruit.y),
        fruitRadius,
        Paint()..color = fruit.color,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _GamePainter oldDelegate) => true;
}

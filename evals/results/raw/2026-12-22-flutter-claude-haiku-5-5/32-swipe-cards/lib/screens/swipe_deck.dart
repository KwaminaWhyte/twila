import 'package:material_ui/material_ui.dart';

/// Shows one product card at a time. Drag a card sideways:
/// more than 100 points to the right likes it, more than 100 points to the
/// left skips it, and a shorter drag springs the card back to the middle.
class SwipeDeck extends StatefulWidget {
  const SwipeDeck({super.key});

  @override
  State<SwipeDeck> createState() => _SwipeDeckState();
}

class _SwipeDeckState extends State<SwipeDeck>
    with SingleTickerProviderStateMixin {
  static const List<String> _products = [
    'Kente scarf',
    'Shea butter',
    'Cocoa powder',
  ];
  static const double _threshold = 100;

  late final AnimationController _springController;

  int _index = 0;
  // Horizontal offset of the current card from the middle.
  double _dragX = 0;
  // Offset the card was released at, used while springing back.
  double _springFrom = 0;
  String _message = '';

  bool get _isDone => _index >= _products.length;

  @override
  void initState() {
    super.initState();
    _springController =
        AnimationController(
          vsync: this,
          duration: const Duration(milliseconds: 300),
        )..addListener(() {
          setState(() {
            _dragX =
                _springFrom * (1 - Curves.easeOut.transform(_springController.value));
          });
        });
  }

  @override
  void dispose() {
    _springController.dispose();
    super.dispose();
  }

  void _onDragStart(DragStartDetails details) {
    // Grabbing a card mid-spring takes over from the animation.
    _springController.stop();
  }

  void _onDragUpdate(DragUpdateDetails details) {
    setState(() {
      _dragX += details.delta.dx;
    });
  }

  void _onDragEnd(DragEndDetails details) {
    if (_dragX > _threshold) {
      _advance('Liked');
    } else if (_dragX < -_threshold) {
      _advance('Skipped');
    } else {
      _springFrom = _dragX;
      _springController.forward(from: 0);
    }
  }

  void _advance(String action) {
    setState(() {
      _message = '$action ${_products[_index]}';
      _index++;
      _dragX = 0;
    });
  }

  Widget _buildCard(BuildContext context) {
    return GestureDetector(
      onHorizontalDragStart: _onDragStart,
      onHorizontalDragUpdate: _onDragUpdate,
      onHorizontalDragEnd: _onDragEnd,
      child: Transform.translate(
        offset: Offset(_dragX, 0),
        child: Transform.rotate(
          angle: _dragX / 1000,
          child: SizedBox(
            width: 280,
            height: 380,
            child: Card(
              elevation: 4,
              child: Center(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Text(
                    _products[_index],
                    textAlign: TextAlign.center,
                    style: Theme.of(context).textTheme.headlineMedium,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Swipe Deck')),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          children: [
            Expanded(
              child: Center(
                child: _isDone
                    ? Text(
                        "That's all for today",
                        style: Theme.of(context).textTheme.headlineSmall,
                      )
                    : _buildCard(context),
              ),
            ),
            SizedBox(
              height: 48,
              child: Center(
                child: Text(
                  _message,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

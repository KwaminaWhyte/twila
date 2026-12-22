import 'package:material_ui/material_ui.dart';

/// Two-player tic-tac-toe on a single device. X always goes first.
class TicTacToe extends StatefulWidget {
  const TicTacToe({super.key});

  @override
  State<TicTacToe> createState() => _TicTacToeState();
}

class _TicTacToeState extends State<TicTacToe> {
  // Every winning line, as indexes into the board (row-major order).
  static const List<List<int>> _winningLines = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
  ];

  late List<String?> _board;
  late String _currentPlayer;
  String? _winner;

  @override
  void initState() {
    super.initState();
    _newGame();
  }

  void _newGame() {
    setState(() {
      _board = List<String?>.filled(9, null);
      _currentPlayer = 'X';
      _winner = null;
    });
  }

  bool get _isDraw => _winner == null && !_board.contains(null);

  bool get _isOver => _winner != null || _isDraw;

  String? _findWinner() {
    for (final line in _winningLines) {
      final mark = _board[line[0]];
      if (mark != null &&
          mark == _board[line[1]] &&
          mark == _board[line[2]]) {
        return mark;
      }
    }
    return null;
  }

  void _play(int index) {
    if (_isOver || _board[index] != null) return;
    setState(() {
      _board[index] = _currentPlayer;
      _winner = _findWinner();
      if (_winner == null) {
        _currentPlayer = _currentPlayer == 'X' ? 'O' : 'X';
      }
    });
  }

  String get _status {
    if (_winner != null) return '$_winner wins!';
    if (_isDraw) return "It's a draw";
    return "$_currentPlayer's turn";
  }

  Widget _buildSquare(int index) {
    final mark = _board[index];
    final isEnabled = !_isOver && mark == null;
    return ElevatedButton(
      onPressed: isEnabled ? () => _play(index) : null,
      style: ElevatedButton.styleFrom(
        textStyle: const TextStyle(fontSize: 40, fontWeight: FontWeight.bold),
      ),
      child: Text(mark ?? '${index + 1}'),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  _status,
                  style: Theme.of(context).textTheme.headlineSmall,
                ),
                const SizedBox(height: 16),
                SizedBox(
                  width: 300,
                  height: 300,
                  child: GridView.count(
                    crossAxisCount: 3,
                    mainAxisSpacing: 8,
                    crossAxisSpacing: 8,
                    physics: const NeverScrollableScrollPhysics(),
                    children: List.generate(9, _buildSquare),
                  ),
                ),
                const SizedBox(height: 16),
                FilledButton(
                  onPressed: _newGame,
                  child: const Text('New game'),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

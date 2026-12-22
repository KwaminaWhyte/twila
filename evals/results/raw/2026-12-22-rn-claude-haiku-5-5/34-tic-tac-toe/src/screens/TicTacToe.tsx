import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

type Player = 'X' | 'O';
type Cell = Player | null;

const LINES: [number, number, number][] = [
  [0, 1, 2],
  [3, 4, 5],
  [6, 7, 8],
  [0, 3, 6],
  [1, 4, 7],
  [2, 5, 8],
  [0, 4, 8],
  [2, 4, 6],
];

function findWinner(board: Cell[]): Player | null {
  for (const [a, b, c] of LINES) {
    const value = board[a];
    if (value !== null && value === board[b] && value === board[c]) {
      return value;
    }
  }
  return null;
}

function emptyBoard(): Cell[] {
  return Array<Cell>(9).fill(null);
}

export function TicTacToe() {
  const [board, setBoard] = useState<Cell[]>(emptyBoard);
  const [turn, setTurn] = useState<Player>('X');

  const winner = findWinner(board);
  const isFull = board.every((cell) => cell !== null);
  const gameOver = winner !== null || isFull;

  const status = winner
    ? `${winner} wins!`
    : isFull
      ? "It's a draw"
      : `${turn}'s turn`;

  function play(index: number) {
    if (gameOver || board[index] !== null) return;
    const next = [...board];
    next[index] = turn;
    setBoard(next);
    setTurn(turn === 'X' ? 'O' : 'X');
  }

  function newGame() {
    setBoard(emptyBoard());
    setTurn('X');
  }

  return (
    <View style={styles.container}>
      <Text style={styles.status}>{status}</Text>

      <View style={styles.board}>
        {board.map((cell, index) => {
          const taken = cell !== null;
          return (
            <Pressable
              key={index}
              onPress={() => play(index)}
              disabled={taken || gameOver}
              accessibilityRole="button"
              accessibilityLabel={`Square ${index + 1}`}
              style={({ pressed }) => [
                styles.square,
                pressed && !taken && !gameOver && styles.squarePressed,
              ]}
            >
              <Text style={[styles.squareText, cell === 'O' && styles.oText]}>
                {cell ?? String(index + 1)}
              </Text>
            </Pressable>
          );
        })}
      </View>

      <Pressable
        onPress={newGame}
        accessibilityRole="button"
        style={({ pressed }) => [styles.newGame, pressed && styles.newGamePressed]}
      >
        <Text style={styles.newGameText}>New game</Text>
      </Pressable>
    </View>
  );
}

export default TicTacToe;

const SQUARE_SIZE = 96;
const GAP = 8;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
  },
  status: {
    fontSize: 28,
    fontWeight: '600',
    marginBottom: 24,
    color: '#111',
  },
  board: {
    width: SQUARE_SIZE * 3 + GAP * 2,
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: GAP,
  },
  square: {
    width: SQUARE_SIZE,
    height: SQUARE_SIZE,
    borderRadius: 12,
    backgroundColor: '#f1f3f5',
    alignItems: 'center',
    justifyContent: 'center',
  },
  squarePressed: {
    backgroundColor: '#dfe3e8',
  },
  squareText: {
    fontSize: 36,
    fontWeight: '700',
    color: '#1971c2',
  },
  oText: {
    color: '#e03131',
  },
  newGame: {
    marginTop: 32,
    paddingVertical: 14,
    paddingHorizontal: 28,
    borderRadius: 10,
    backgroundColor: '#212529',
  },
  newGamePressed: {
    opacity: 0.7,
  },
  newGameText: {
    color: '#fff',
    fontSize: 18,
    fontWeight: '600',
  },
});

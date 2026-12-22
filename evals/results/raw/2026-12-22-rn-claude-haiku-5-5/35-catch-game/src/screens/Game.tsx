import { useEffect, useMemo, useRef, useState } from 'react';
import { PanResponder, StyleSheet, Text, View, useWindowDimensions } from 'react-native';
import { useRouter } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Canvas, Circle, Rect } from '@shopify/react-native-skia';

const BASKET_W = 110;
const BASKET_H = 22;
const BASKET_GAP = 40; // distance from the bottom of the screen (above the safe area)
const FRUIT_R = 16;
const MAX_MISSES = 3;
const FRUIT_COLORS = ['#ff595e', '#ffca3a', '#8ac926', '#1982c4', '#6a4c93', '#ff924c'];

type Fruit = {
  id: number;
  x: number;
  y: number;
  vy: number;
  color: string;
  counted: boolean; // true once it has reached the basket row and been scored or missed
};

// Mutable game state, updated every frame without causing re-renders.
type World = {
  basketX: number;
  target: number; // where the finger is
  fruits: Fruit[];
  score: number;
  misses: number;
  elapsed: number;
  spawnIn: number;
  nextId: number;
  over: boolean;
};

// What gets drawn; copied out of the world once per frame.
type Snapshot = {
  basketX: number;
  fruits: Fruit[];
  score: number;
  misses: number;
};

export default function Game() {
  const router = useRouter();
  const { width, height } = useWindowDimensions();
  const insets = useSafeAreaInsets();

  const basketTop = height - insets.bottom - BASKET_GAP - BASKET_H;

  const world = useRef<World>({
    basketX: width / 2,
    target: width / 2,
    fruits: [],
    score: 0,
    misses: 0,
    elapsed: 0,
    spawnIn: 0,
    nextId: 1,
    over: false,
  });

  const [snap, setSnap] = useState<Snapshot>({
    basketX: width / 2,
    fruits: [],
    score: 0,
    misses: 0,
  });

  // The basket follows the finger anywhere on the screen.
  const panResponder = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: () => true,
        onMoveShouldSetPanResponder: () => true,
        onPanResponderGrant: (_e, g) => {
          world.current.target = g.x0;
        },
        onPanResponderMove: (_e, g) => {
          world.current.target = g.moveX;
        },
      }),
    [],
  );

  useEffect(() => {
    const w = world.current;
    if (w.over) return;

    const half = BASKET_W / 2;
    let raf = 0;
    let last = 0;

    const step = (now: number) => {
      const dt = last ? Math.min((now - last) / 1000, 0.05) : 0;
      last = now;
      w.elapsed += dt;

      // Basket follows the finger, kept on screen.
      w.basketX = Math.min(width - half, Math.max(half, w.target));

      // Spawn fruit from the top; spawns get more frequent over time.
      w.spawnIn -= dt;
      if (w.spawnIn <= 0) {
        w.spawnIn = Math.max(0.45, 1.0 - w.elapsed * 0.01) * (0.8 + Math.random() * 0.4);
        const speed = Math.min(520, 140 + w.elapsed * 6) * (0.85 + Math.random() * 0.3);
        w.fruits.push({
          id: w.nextId++,
          x: FRUIT_R + Math.random() * (width - 2 * FRUIT_R),
          y: -FRUIT_R,
          vy: speed,
          color: FRUIT_COLORS[Math.floor(Math.random() * FRUIT_COLORS.length)],
          counted: false,
        });
      }

      // Move fruit. When a fruit reaches the basket row it is either caught
      // (score 1, removed) or missed (counts against the limit, keeps falling).
      const remaining: Fruit[] = [];
      for (const f of w.fruits) {
        f.y += f.vy * dt;
        if (!f.counted && f.y + FRUIT_R >= basketTop) {
          f.counted = true;
          if (Math.abs(f.x - w.basketX) <= half) {
            w.score += 1;
            continue;
          }
          w.misses += 1;
        }
        if (f.y - FRUIT_R <= height) remaining.push(f);
      }
      w.fruits = remaining;

      if (w.misses >= MAX_MISSES) {
        w.over = true;
      }

      setSnap({
        basketX: w.basketX,
        fruits: [...w.fruits],
        score: w.score,
        misses: w.misses,
      });

      if (w.over) {
        router.replace({ pathname: '/game-over', params: { score: String(w.score) } });
        return;
      }
      raf = requestAnimationFrame(step);
    };

    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [width, height, basketTop, router]);

  return (
    <View style={styles.root} {...panResponder.panHandlers}>
      <Canvas style={[StyleSheet.absoluteFill, { width, height }]}>
        <Rect x={0} y={0} width={width} height={height} color="#101828" />
        {snap.fruits.map((f) => (
          <Circle key={f.id} cx={f.x} cy={f.y} r={FRUIT_R} color={f.color} />
        ))}
        <Rect
          x={snap.basketX - BASKET_W / 2}
          y={basketTop}
          width={BASKET_W}
          height={BASKET_H}
          color="#f5c04a"
        />
      </Canvas>

      <View style={[styles.hud, { top: insets.top + 8 }]} pointerEvents="none">
        <Text style={styles.hudText}>{`Score: ${snap.score}`}</Text>
        <Text style={styles.hudText}>{`Missed: ${snap.misses}/${MAX_MISSES}`}</Text>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: '#101828',
    overflow: 'hidden',
  },
  hud: {
    position: 'absolute',
    left: 0,
    right: 0,
    alignItems: 'center',
    gap: 2,
  },
  hudText: {
    color: '#e4e7ec',
    fontSize: 22,
    fontWeight: '700',
  },
});

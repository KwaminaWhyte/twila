import { useEffect, useState } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, View } from 'react-native';

const CITIES = ['Accra', 'Kumasi', 'Tamale'] as const;
type City = (typeof CITIES)[number];

type WeatherData = {
  city: string;
  temp: number;
  summary: string;
};

type WeatherState =
  | { status: 'loading' }
  | { status: 'success'; data: WeatherData }
  | { status: 'error' };

const WEATHER_URL = 'https://api.example.com/weather';

function isWeatherData(value: unknown): value is WeatherData {
  if (typeof value !== 'object' || value === null) return false;
  const v = value as Record<string, unknown>;
  return typeof v.city === 'string' && typeof v.temp === 'number' && typeof v.summary === 'string';
}

export function Weather() {
  const [city, setCity] = useState<City>('Accra');
  const [state, setState] = useState<WeatherState>({ status: 'loading' });

  useEffect(() => {
    const controller = new AbortController();
    setState({ status: 'loading' });

    async function load() {
      try {
        const response = await fetch(`${WEATHER_URL}?city=${encodeURIComponent(city)}`, {
          signal: controller.signal,
        });
        if (!response.ok) {
          throw new Error(`Request failed with status ${response.status}`);
        }
        const json: unknown = await response.json();
        if (!isWeatherData(json)) {
          throw new Error('Unexpected response shape');
        }
        if (!controller.signal.aborted) {
          setState({ status: 'success', data: json });
        }
      } catch {
        if (!controller.signal.aborted) {
          setState({ status: 'error' });
        }
      }
    }

    load();
    return () => controller.abort();
  }, [city]);

  return (
    <View style={styles.container}>
      <View style={styles.buttons}>
        {CITIES.map((name) => {
          const selected = name === city;
          return (
            <Pressable
              key={name}
              onPress={() => setCity(name)}
              accessibilityRole="button"
              accessibilityState={{ selected }}
              style={[styles.button, selected && styles.buttonSelected]}
            >
              <Text style={[styles.buttonText, selected && styles.buttonTextSelected]}>{name}</Text>
            </Pressable>
          );
        })}
      </View>

      {state.status === 'loading' && <ActivityIndicator size="large" />}

      {state.status === 'success' && (
        <View style={styles.result}>
          <Text style={styles.title}>{`Weather in ${city}`}</Text>
          <Text style={styles.temp}>{`${state.data.temp}°`}</Text>
          <Text style={styles.summary}>{state.data.summary}</Text>
        </View>
      )}

      {state.status === 'error' && (
        <Text style={styles.error}>{`Couldn't get the weather for ${city}`}</Text>
      )}
    </View>
  );
}

export default Weather;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
    gap: 24,
  },
  buttons: {
    flexDirection: 'row',
    gap: 12,
  },
  button: {
    paddingVertical: 10,
    paddingHorizontal: 16,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: '#1e6fd9',
  },
  buttonSelected: {
    backgroundColor: '#1e6fd9',
  },
  buttonText: {
    fontSize: 16,
    color: '#1e6fd9',
  },
  buttonTextSelected: {
    color: '#fff',
    fontWeight: '600',
  },
  result: {
    alignItems: 'center',
    gap: 8,
  },
  title: {
    fontSize: 20,
    color: '#333',
  },
  temp: {
    fontSize: 64,
    fontWeight: '200',
    color: '#111',
  },
  summary: {
    fontSize: 18,
    color: '#555',
  },
  error: {
    fontSize: 16,
    color: '#b00020',
    textAlign: 'center',
  },
});

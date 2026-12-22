import { useCallback, useEffect, useState } from 'react';
import {
  ActivityIndicator,
  FlatList,
  RefreshControl,
  StyleSheet,
  Text,
  View,
} from 'react-native';

const RATES_URL = 'https://api.example.com/rates';

type Rate = {
  code: string;
  rate: number;
};

type RatesResponse = {
  updated: string;
  rates: Rate[];
};

const fetchRates = async (signal?: AbortSignal): Promise<RatesResponse> => {
  const response = await fetch(RATES_URL, { signal });
  if (!response.ok) {
    throw new Error(`Request failed with status ${response.status}`);
  }
  return (await response.json()) as RatesResponse;
};

export function Rates() {
  const [data, setData] = useState<RatesResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Initial load, cancelled if the screen unmounts.
  useEffect(() => {
    const controller = new AbortController();

    fetchRates(controller.signal)
      .then((json) => {
        setData(json);
        setError(null);
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setError('Could not load rates');
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setLoading(false);
        }
      });

    return () => controller.abort();
  }, []);

  // Pull-to-refresh: fetch again, keep the previous rates on failure.
  const onRefresh = useCallback(async () => {
    setRefreshing(true);
    try {
      setData(await fetchRates());
      setError(null);
    } catch {
      setError('Could not load rates');
    } finally {
      setRefreshing(false);
    }
  }, []);

  if (loading && !data) {
    return (
      <View style={styles.centered}>
        <ActivityIndicator />
      </View>
    );
  }

  return (
    <View style={styles.container}>
      {data ? <Text style={styles.updated}>{`Updated ${data.updated}`}</Text> : null}
      <FlatList
        data={data?.rates ?? []}
        keyExtractor={(item) => item.code}
        renderItem={({ item }) => (
          <View style={styles.row}>
            <Text style={styles.rowText}>{`${item.code} ${item.rate.toFixed(2)}`}</Text>
          </View>
        )}
        ListEmptyComponent={
          <View style={styles.empty}>
            <Text style={styles.emptyText}>{error ?? 'No rates available'}</Text>
          </View>
        }
        alwaysBounceVertical
        refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  centered: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#fff',
  },
  updated: {
    fontSize: 14,
    color: '#666',
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  row: {
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ddd',
  },
  rowText: {
    fontSize: 17,
  },
  empty: {
    padding: 24,
    alignItems: 'center',
  },
  emptyText: {
    fontSize: 15,
    color: '#666',
  },
});

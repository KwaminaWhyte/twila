import { useEffect, useRef, useState } from 'react';
import { FlatList, StyleSheet, Text, View } from 'react-native';
import NetInfo from '@react-native-community/netinfo';

import {
  fetchPrices,
  loadCachedPrices,
  saveCachedPrices,
  type Price,
} from '../services/pricesCache';

export function Prices() {
  const [prices, setPrices] = useState<Price[]>([]);
  const [isOffline, setIsOffline] = useState(false);
  const wasOfflineRef = useRef(false);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;

    const refresh = async () => {
      try {
        const latest = await fetchPrices();
        if (!mountedRef.current) return;
        setPrices(latest);
        await saveCachedPrices(latest);
      } catch {
        // Keep showing the saved prices if the request fails.
      }
    };

    // Show saved prices straight away, before any network request.
    loadCachedPrices().then((cached) => {
      if (mountedRef.current && cached) {
        setPrices(cached);
      }
    });

    refresh();

    const unsubscribe = NetInfo.addEventListener((state) => {
      const offline = state.isConnected === false;
      setIsOffline(offline);

      // Connection came back: fetch fresh prices.
      if (wasOfflineRef.current && !offline) {
        refresh();
      }
      wasOfflineRef.current = offline;
    });

    return () => {
      mountedRef.current = false;
      unsubscribe();
    };
  }, []);

  return (
    <View style={styles.container}>
      <Text style={styles.title}>Prices</Text>
      {isOffline ? (
        <Text style={styles.offline}>Offline: showing saved prices</Text>
      ) : null}
      <FlatList
        data={prices}
        keyExtractor={(entry, index) => `${index}-${entry.item}`}
        renderItem={({ item }) => (
          <Text style={styles.row}>{`${item.item}: ${item.price.toFixed(2)}`}</Text>
        )}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    paddingHorizontal: 16,
  },
  title: {
    fontSize: 24,
    fontWeight: '700',
    paddingVertical: 12,
  },
  offline: {
    color: '#8a6d00',
    backgroundColor: '#fff4cc',
    padding: 8,
    borderRadius: 6,
    marginBottom: 8,
  },
  row: {
    fontSize: 16,
    paddingVertical: 10,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ccc',
  },
});

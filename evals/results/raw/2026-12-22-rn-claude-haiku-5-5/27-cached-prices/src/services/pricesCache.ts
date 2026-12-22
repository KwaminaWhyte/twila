import AsyncStorage from '@react-native-async-storage/async-storage';

export type Price = {
  item: string;
  price: number;
};

const PRICES_URL = 'https://api.example.com/prices';
const CACHE_KEY = 'prices:v1';

/** Fetches the latest prices from the API. Throws on network or HTTP errors. */
export async function fetchPrices(): Promise<Price[]> {
  const response = await fetch(PRICES_URL);
  if (!response.ok) {
    throw new Error(`Failed to load prices: ${response.status}`);
  }
  const data: unknown = await response.json();
  return parsePrices(data);
}

/** Returns the last saved prices, or null if nothing valid is saved. */
export async function loadCachedPrices(): Promise<Price[] | null> {
  try {
    const raw = await AsyncStorage.getItem(CACHE_KEY);
    if (raw === null) {
      return null;
    }
    return parsePrices(JSON.parse(raw));
  } catch {
    return null;
  }
}

/** Saves prices to the device so they can be shown on the next launch. */
export async function saveCachedPrices(prices: Price[]): Promise<void> {
  await AsyncStorage.setItem(CACHE_KEY, JSON.stringify(prices));
}

function parsePrices(data: unknown): Price[] {
  if (!Array.isArray(data)) {
    throw new Error('Unexpected prices response');
  }
  return data.map((entry) => ({
    item: String(entry.item),
    price: Number(entry.price),
  }));
}

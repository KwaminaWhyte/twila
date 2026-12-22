import AsyncStorage from '@react-native-async-storage/async-storage';
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';

const STORAGE_KEY = 'favourites';

type FavouritesContextValue = {
  favouriteIds: string[];
  isFavourite: (id: string) => boolean;
  toggleFavourite: (id: string) => void;
};

const FavouritesContext = createContext<FavouritesContextValue | null>(null);

export function FavouritesProvider({ children }: { children: ReactNode }) {
  const [favouriteIds, setFavouriteIds] = useState<string[]>([]);
  const [loaded, setLoaded] = useState(false);

  // Load saved favourites once on launch. Children are not rendered until this
  // finishes, so no screen shows a stale count.
  useEffect(() => {
    let active = true;
    AsyncStorage.getItem(STORAGE_KEY)
      .then((raw) => {
        if (!active || !raw) return;
        const parsed: unknown = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          setFavouriteIds(parsed.filter((id): id is string => typeof id === 'string'));
        }
      })
      .catch(() => {
        // Corrupt or unreadable storage: start with no favourites.
      })
      .finally(() => {
        if (active) setLoaded(true);
      });
    return () => {
      active = false;
    };
  }, []);

  // Persist after every change, but only once the initial load has finished so
  // the empty default never overwrites saved data.
  useEffect(() => {
    if (!loaded) return;
    AsyncStorage.setItem(STORAGE_KEY, JSON.stringify(favouriteIds)).catch(() => {
      // Ignore write failures; the in-memory state is still correct.
    });
  }, [favouriteIds, loaded]);

  const toggleFavourite = useCallback((id: string) => {
    setFavouriteIds((prev) =>
      prev.includes(id) ? prev.filter((existing) => existing !== id) : [...prev, id]
    );
  }, []);

  const isFavourite = useCallback((id: string) => favouriteIds.includes(id), [favouriteIds]);

  const value = useMemo(
    () => ({ favouriteIds, isFavourite, toggleFavourite }),
    [favouriteIds, isFavourite, toggleFavourite]
  );

  if (!loaded) return null;

  return <FavouritesContext.Provider value={value}>{children}</FavouritesContext.Provider>;
}

export function useFavourites(): FavouritesContextValue {
  const context = useContext(FavouritesContext);
  if (!context) {
    throw new Error('useFavourites must be used inside a FavouritesProvider');
  }
  return context;
}

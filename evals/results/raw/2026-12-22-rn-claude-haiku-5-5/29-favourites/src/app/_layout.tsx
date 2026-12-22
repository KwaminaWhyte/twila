import { Stack } from 'expo-router';

import { FavouritesProvider } from '../context/FavouritesContext';

export default function RootLayout() {
  return (
    <FavouritesProvider>
      <Stack>
        <Stack.Screen name="index" options={{ title: 'Catalog' }} />
        <Stack.Screen name="favourites" options={{ title: 'Favourites' }} />
      </Stack>
    </FavouritesProvider>
  );
}

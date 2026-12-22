import { router } from 'expo-router';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { useFavourites } from '../context/FavouritesContext';
import { products, type Product } from '../data/products';

export function Catalog() {
  const { favouriteIds, isFavourite, toggleFavourite } = useFavourites();

  return (
    <View style={styles.container}>
      <Pressable
        accessibilityRole="button"
        onPress={() => router.push('/favourites')}
        style={({ pressed }) => [styles.favouritesButton, pressed && styles.pressed]}>
        <Text style={styles.favouritesButtonText}>{`Favourites (${favouriteIds.length})`}</Text>
      </Pressable>

      {products.map((product) => (
        <ProductRow
          key={product.id}
          product={product}
          favourite={isFavourite(product.id)}
          onToggle={() => toggleFavourite(product.id)}
        />
      ))}
    </View>
  );
}

export default Catalog;

function ProductRow({
  product,
  favourite,
  onToggle,
}: {
  product: Product;
  favourite: boolean;
  onToggle: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected: favourite }}
      onPress={onToggle}
      style={({ pressed }) => [styles.row, pressed && styles.pressed]}>
      <Text style={styles.rowText}>{product.name}</Text>
      {favourite ? <Text style={styles.heart}>♥</Text> : null}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    padding: 16,
    gap: 8,
  },
  favouritesButton: {
    minHeight: 48,
    borderRadius: 8,
    backgroundColor: '#1F2937',
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 8,
  },
  favouritesButtonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  row: {
    minHeight: 56,
    paddingHorizontal: 16,
    borderRadius: 8,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#D1D5DB',
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  rowText: {
    fontSize: 16,
    color: '#111827',
  },
  heart: {
    fontSize: 22,
    color: '#C0392B',
  },
  pressed: {
    opacity: 0.7,
  },
});

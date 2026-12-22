import { FlatList, StyleSheet, Text, View } from 'react-native';

import { useFavourites } from '../context/FavouritesContext';
import { products } from '../data/products';

export function Favourites() {
  const { favouriteIds } = useFavourites();
  const favourites = products.filter((product) => favouriteIds.includes(product.id));

  if (favourites.length === 0) {
    return (
      <View style={styles.empty}>
        <Text style={styles.emptyText}>No favourites yet</Text>
      </View>
    );
  }

  return (
    <FlatList
      style={styles.list}
      contentContainerStyle={styles.listContent}
      data={favourites}
      keyExtractor={(product) => product.id}
      renderItem={({ item }) => (
        <View style={styles.row}>
          <Text style={styles.rowText}>{item.name}</Text>
          <Text style={styles.heart}>♥</Text>
        </View>
      )}
    />
  );
}

export default Favourites;

const styles = StyleSheet.create({
  empty: {
    flex: 1,
    backgroundColor: '#fff',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 16,
  },
  emptyText: {
    fontSize: 16,
    color: '#6B7280',
  },
  list: {
    flex: 1,
    backgroundColor: '#fff',
  },
  listContent: {
    padding: 16,
    gap: 8,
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
});

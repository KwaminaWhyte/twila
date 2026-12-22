import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

const PRODUCT_NAME = 'Kente scarf';
const PRODUCT_PRICE = 120;
const MIN_QUANTITY = 1;
const MAX_QUANTITY = 10;

function formatAmount(amount: number): string {
  return amount.toFixed(2);
}

export function ProductDetail() {
  const [quantity, setQuantity] = useState(MIN_QUANTITY);
  // Quantity captured at the moment "Add to cart" was tapped, so later
  // stepper changes don't alter the confirmation message.
  const [addedQuantity, setAddedQuantity] = useState<number | null>(null);

  const total = PRODUCT_PRICE * quantity;
  const canDecrease = quantity > MIN_QUANTITY;
  const canIncrease = quantity < MAX_QUANTITY;

  return (
    <View style={styles.container}>
      <Text style={styles.title}>{PRODUCT_NAME}</Text>
      <Text style={styles.price}>{`Price: ${formatAmount(PRODUCT_PRICE)}`}</Text>

      <View style={styles.stepperRow}>
        <Text style={styles.label}>{`Quantity: ${quantity}`}</Text>
        <View style={styles.stepper}>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Decrease quantity"
            disabled={!canDecrease}
            onPress={() => setQuantity((q) => Math.max(MIN_QUANTITY, q - 1))}
            style={[styles.stepButton, !canDecrease && styles.stepButtonDisabled]}
          >
            <Text style={styles.stepButtonText}>-</Text>
          </Pressable>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Increase quantity"
            disabled={!canIncrease}
            onPress={() => setQuantity((q) => Math.min(MAX_QUANTITY, q + 1))}
            style={[styles.stepButton, !canIncrease && styles.stepButtonDisabled]}
          >
            <Text style={styles.stepButtonText}>+</Text>
          </Pressable>
        </View>
      </View>

      <Text style={styles.total}>{`Total: ${formatAmount(total)}`}</Text>

      <Pressable
        accessibilityRole="button"
        onPress={() => setAddedQuantity(quantity)}
        style={({ pressed }) => [styles.addButton, pressed && styles.addButtonPressed]}
      >
        <Text style={styles.addButtonText}>Add to cart</Text>
      </Pressable>

      {addedQuantity !== null && (
        <Text style={styles.message}>{`Added ${addedQuantity} to cart`}</Text>
      )}
    </View>
  );
}

export default ProductDetail;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
    padding: 24,
    gap: 16,
  },
  title: {
    fontSize: 28,
    fontWeight: '700',
    color: '#111',
  },
  price: {
    fontSize: 18,
    color: '#333',
  },
  stepperRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  label: {
    fontSize: 18,
    color: '#111',
  },
  stepper: {
    flexDirection: 'row',
    gap: 12,
  },
  stepButton: {
    width: 44,
    height: 44,
    borderRadius: 22,
    borderWidth: 1,
    borderColor: '#111',
    alignItems: 'center',
    justifyContent: 'center',
  },
  stepButtonDisabled: {
    borderColor: '#bbb',
  },
  stepButtonText: {
    fontSize: 22,
    color: '#111',
  },
  total: {
    fontSize: 20,
    fontWeight: '600',
    color: '#111',
  },
  addButton: {
    marginTop: 8,
    backgroundColor: '#111',
    paddingVertical: 14,
    borderRadius: 8,
    alignItems: 'center',
  },
  addButtonPressed: {
    opacity: 0.8,
  },
  addButtonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  message: {
    fontSize: 16,
    color: '#2e7d32',
    textAlign: 'center',
  },
});

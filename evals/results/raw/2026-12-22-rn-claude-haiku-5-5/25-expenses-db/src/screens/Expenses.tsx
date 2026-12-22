import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  FlatList,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { useSQLiteContext } from 'expo-sqlite';

import {
  CATEGORIES,
  type Category,
  type Expense,
  addExpense,
  clearExpenses,
  formatCents,
  listExpenses,
  parseAmountToCents,
} from '../db/expenses';

export default function Expenses() {
  const db = useSQLiteContext();
  const [expenses, setExpenses] = useState<Expense[]>([]);
  const [amount, setAmount] = useState('');
  const [category, setCategory] = useState<Category>('Food');

  const reload = useCallback(async () => {
    setExpenses(await listExpenses(db));
  }, [db]);

  useEffect(() => {
    let active = true;
    listExpenses(db).then((rows) => {
      if (active) {
        setExpenses(rows);
      }
    });
    return () => {
      active = false;
    };
  }, [db]);

  const totalCents = expenses.reduce((sum, expense) => sum + expense.amountCents, 0);

  const handleAdd = async () => {
    const cents = parseAmountToCents(amount);
    if (cents === null) {
      return;
    }
    await addExpense(db, category, cents);
    setAmount('');
    await reload();
  };

  const handleClearAll = async () => {
    await clearExpenses(db);
    await reload();
  };

  return (
    <View style={styles.container}>
      <Text style={styles.total}>{`Total: ${formatCents(totalCents)}`}</Text>

      <Text style={styles.label}>Amount</Text>
      <TextInput
        style={styles.input}
        value={amount}
        onChangeText={setAmount}
        keyboardType="decimal-pad"
        placeholder="0.00"
      />

      <Text style={styles.label}>Category</Text>
      <View style={styles.categoryRow}>
        {CATEGORIES.map((name) => {
          const selected = name === category;
          return (
            <Pressable
              key={name}
              accessibilityRole="button"
              accessibilityState={{ selected }}
              onPress={() => setCategory(name)}
              style={[styles.categoryChip, selected && styles.categoryChipSelected]}
            >
              <Text style={selected ? styles.categoryTextSelected : styles.categoryText}>
                {name}
              </Text>
            </Pressable>
          );
        })}
      </View>

      <Button title="Add" onPress={handleAdd} />

      <FlatList
        style={styles.list}
        data={expenses}
        keyExtractor={(item) => String(item.id)}
        renderItem={({ item }) => (
          <View style={styles.row}>
            <Text style={styles.rowText}>
              {`${item.category} ${formatCents(item.amountCents)}`}
            </Text>
          </View>
        )}
      />

      <Button title="Clear all" color="#c00" onPress={handleClearAll} />
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    padding: 16,
    paddingTop: 60,
    backgroundColor: '#fff',
    gap: 8,
  },
  total: {
    fontSize: 24,
    fontWeight: '600',
    marginBottom: 8,
  },
  label: {
    fontSize: 14,
    color: '#555',
    marginTop: 4,
  },
  input: {
    borderWidth: 1,
    borderColor: '#ccc',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 16,
  },
  categoryRow: {
    flexDirection: 'row',
    gap: 8,
  },
  categoryChip: {
    flex: 1,
    borderWidth: 1,
    borderColor: '#999',
    borderRadius: 8,
    paddingVertical: 10,
    alignItems: 'center',
  },
  categoryChipSelected: {
    backgroundColor: '#1d4ed8',
    borderColor: '#1d4ed8',
  },
  categoryText: {
    color: '#333',
  },
  categoryTextSelected: {
    color: '#fff',
    fontWeight: '600',
  },
  list: {
    flex: 1,
    marginVertical: 8,
  },
  row: {
    paddingVertical: 12,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ddd',
  },
  rowText: {
    fontSize: 16,
  },
});

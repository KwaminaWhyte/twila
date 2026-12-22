import { useEffect, useMemo, useState } from 'react';
import {
  ActivityIndicator,
  FlatList,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

type Person = {
  id: number;
  name: string;
  team: string;
};

const PEOPLE_URL = 'https://api.example.com/people';

export function People() {
  const [people, setPeople] = useState<Person[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState('');

  useEffect(() => {
    let active = true;

    fetch(PEOPLE_URL)
      .then((response) => response.json() as Promise<Person[]>)
      .then((data) => {
        if (active) setPeople(data);
      })
      .catch(() => {
        // Leave the list empty if the request fails.
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, []);

  const filteredPeople = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (needle === '') return people;
    return people.filter((person) =>
      person.name.toLowerCase().includes(needle),
    );
  }, [people, query]);

  return (
    <SafeAreaView style={styles.container} edges={['top']}>
      <TextInput
        style={styles.search}
        placeholder="Search people"
        value={query}
        onChangeText={setQuery}
        autoCorrect={false}
        autoCapitalize="none"
        clearButtonMode="while-editing"
        returnKeyType="search"
      />

      {loading ? (
        <View style={styles.center}>
          <ActivityIndicator />
        </View>
      ) : filteredPeople.length === 0 ? (
        <View style={styles.center}>
          <Text style={styles.empty}>No one matches</Text>
        </View>
      ) : (
        <FlatList
          data={filteredPeople}
          keyExtractor={(person) => String(person.id)}
          keyboardShouldPersistTaps="handled"
          renderItem={({ item }) => (
            <View style={styles.row}>
              <Text style={styles.name}>{item.name}</Text>
              <Text style={styles.team}>{item.team}</Text>
            </View>
          )}
          ItemSeparatorComponent={() => <View style={styles.separator} />}
        />
      )}
    </SafeAreaView>
  );
}

export default People;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  search: {
    marginHorizontal: 16,
    marginVertical: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: 10,
    backgroundColor: '#f2f2f4',
    fontSize: 16,
  },
  center: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  row: {
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  name: {
    fontSize: 16,
    fontWeight: '600',
    color: '#111',
  },
  team: {
    marginTop: 2,
    fontSize: 14,
    color: '#666',
  },
  separator: {
    height: StyleSheet.hairlineWidth,
    backgroundColor: '#ddd',
    marginLeft: 16,
  },
  empty: {
    fontSize: 16,
    color: '#666',
  },
});

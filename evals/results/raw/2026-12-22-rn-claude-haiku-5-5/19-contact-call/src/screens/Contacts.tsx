import { router } from 'expo-router';
import { FlatList, Pressable, StyleSheet, Text, View } from 'react-native';

import { Contact, contacts } from '../data/contacts';

const sortedContacts = [...contacts].sort((a, b) => a.name.localeCompare(b.name));

export function Contacts() {
  return (
    <FlatList
      style={styles.list}
      data={sortedContacts}
      keyExtractor={(item) => item.id}
      renderItem={({ item }) => <ContactRow contact={item} />}
      ItemSeparatorComponent={Separator}
    />
  );
}

function ContactRow({ contact }: { contact: Contact }) {
  return (
    <Pressable
      accessibilityRole="button"
      style={({ pressed }) => [styles.row, pressed && styles.rowPressed]}
      onPress={() => router.push({ pathname: '/contact/[id]', params: { id: contact.id } })}>
      <Text style={styles.name}>{contact.name}</Text>
    </Pressable>
  );
}

function Separator() {
  return <View style={styles.separator} />;
}

export default Contacts;

const styles = StyleSheet.create({
  list: {
    flex: 1,
    backgroundColor: '#fff',
  },
  row: {
    paddingVertical: 16,
    paddingHorizontal: 20,
  },
  rowPressed: {
    backgroundColor: '#f2f2f2',
  },
  name: {
    fontSize: 17,
    color: '#000',
  },
  separator: {
    height: StyleSheet.hairlineWidth,
    backgroundColor: '#ccc',
    marginLeft: 20,
  },
});

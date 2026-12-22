export type Contact = {
  id: string;
  name: string;
  number: string;
};

export const contacts: Contact[] = [
  { id: 'kofi-boateng', name: 'Kofi Boateng', number: '0201234567' },
  { id: 'ama-mensah', name: 'Ama Mensah', number: '0244123456' },
  { id: 'efua-owusu', name: 'Efua Owusu', number: '0551234567' },
];

export function findContact(id: string): Contact | undefined {
  return contacts.find((contact) => contact.id === id);
}

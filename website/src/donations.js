import { createHmac, timingSafeEqual } from 'node:crypto';

const signed = ['version', 'id', 'amount_raw', 'donator_name', 'donator_email'];
const contact = /(https?:|www\.|\S+@\S+|\b[\w-]+\.(com|net|org|id|io|co|me|xyz|top|site|online|link|shop)\b|\+?\d[\d\s().-]{7,}\d)/i;
const invisible = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]+/gu;

const clean = (value, limit) => {
  const text = String(value ?? '').replace(invisible, ' ').replace(/\s+/g, ' ').trim();
  return [...text].slice(0, limit).join('');
};

export function isFromSaweria(donation, signature, key) {
  const expected = createHmac('sha256', key).update(signed.map((name) => donation[name]).join('')).digest('hex');
  const given = Buffer.from(String(signature ?? ''));
  return given.length === expected.length && timingSafeEqual(given, Buffer.from(expected));
}

export function maskEmail(value) {
  const user = clean(value, 200).split('@')[0];
  return user ? `${[...user].slice(0, Math.min(2, [...user].length - 1)).join('')}****@****` : '';
}

export function maskName(value) {
  const name = clean(value, 200);
  if (!name) return 'Someone';
  if (contact.test(name)) return `${[...name][0]}****`;
  return `${[...name.split(' ')[0]].slice(0, 20).join('')} ****`;
}

export function forDisplay(donation) {
  const message = clean(donation.message, 240);
  return {
    name: maskName(donation.donator_name),
    email: maskEmail(donation.donator_email),
    message: contact.test(message) ? '' : message,
    date: new Date(donation.created_at).toISOString().slice(0, 10),
  };
}

export function fileFor(donation) {
  const newestFirst = String(1e14 - Date.parse(donation.created_at)).padStart(14, '0');
  return `donations/${newestFirst}-${donation.id}.json`;
}

export const isValid = (donation) =>
  donation?.type === 'donation' && /^[\w-]{1,64}$/.test(donation.id) && Date.parse(donation.created_at) > 0;

export const isTest = (donation) => /^[0-]+$/.test(donation.id);

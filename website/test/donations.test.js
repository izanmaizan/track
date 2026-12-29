import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import test from 'node:test';
import { fileFor, forDisplay, isFromSaweria, isTest, isValid, maskEmail, maskName } from '../src/donations.js';

const donation = {
  version: '2022.01',
  created_at: '2026-12-29T08:00:00+07:00',
  id: '5a3f0c1e-0000-4000-8000-000000000001',
  type: 'donation',
  amount_raw: 25000,
  donator_name: 'Budi Santoso',
  donator_email: 'budi.santoso@example.com',
  message: 'Semangat  terus!',
};
const sign = (d, key) =>
  createHmac('sha256', key).update(`${d.version}${d.id}${d.amount_raw}${d.donator_name}${d.donator_email}`).digest('hex');

test('only a signature made with the stream key is accepted', () => {
  assert.equal(isFromSaweria(donation, sign(donation, 'key'), 'key'), true);
  assert.equal(isFromSaweria(donation, sign(donation, 'other'), 'key'), false);
  assert.equal(isFromSaweria({ ...donation, donator_name: 'Eve' }, sign(donation, 'key'), 'key'), false);
  for (const bad of [null, undefined, '', 'short']) assert.equal(isFromSaweria(donation, bad, 'key'), false);
});

test('the surname, the address and the amount never reach the page', () => {
  assert.deepEqual(forDisplay(donation), { name: 'Budi ****', email: 'bu****@****', message: 'Semangat terus!', date: '2026-12-29' });
  assert.doesNotMatch(JSON.stringify(forDisplay(donation)), /santoso|example|25000/i);
});

test('short and unusual names and addresses stay hidden', () => {
  assert.equal(maskEmail('a@b.co'), '****@****');
  assert.equal(maskEmail('ab@b.co'), 'a****@****');
  assert.equal(maskEmail(''), '');
  assert.equal(maskName(''), 'Someone');
  assert.equal(maskName('budi@example.com'), 'b****');
  assert.equal(maskName('081234567890'), '0****');
});

test('links and contact details are not published', () => {
  for (const message of ['see https://spam.example', 'judi.com now', 'wa 0812-3456-7890', 'mail a@b.co'])
    assert.equal(forDisplay({ ...donation, message }).message, '');
  assert.equal(forDisplay({ ...donation, message: 'Versi 0.2.0 keren' }).message, 'Versi 0.2.0 keren');
});

test('newer donations come first and a retry replaces the same file', () => {
  const later = { ...donation, created_at: '2026-12-30T08:00:00+07:00' };
  assert.ok(fileFor(later) < fileFor(donation));
  assert.equal(fileFor(donation), fileFor({ ...donation }));
});

test('broken and test donations are recognized', () => {
  assert.equal(isValid(donation), true);
  assert.equal(isValid({ ...donation, id: '../x' }), false);
  assert.equal(isValid({ ...donation, created_at: 'soon' }), false);
  assert.equal(isTest({ ...donation, id: '00000000-0000-0000-0000-000000000000' }), true);
  assert.equal(isTest(donation), false);
});

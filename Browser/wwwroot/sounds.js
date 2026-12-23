// The converted sounds, the disc image and the instruments all stay in this browser's own database.
const pending = new Map();
let sounds = new Map(), files = new Map(), database;

function open() {
    return new Promise((resolve, reject) => {
        const request = indexedDB.open('redisabuse', 1);
        request.onupgradeneeded = () => {
            request.result.createObjectStore('sounds');
            request.result.createObjectStore('files');
        };
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });
}

function readAll(name) {
    return new Promise((resolve, reject) => {
        const entries = new Map();
        const request = database.transaction(name).objectStore(name).openCursor();
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
            const cursor = request.result;
            if (!cursor) return resolve(entries);
            entries.set(cursor.key, cursor.value);
            cursor.continue();
        };
    });
}

function write(name, change) {
    return new Promise((resolve, reject) => {
        if (!database) return reject(new Error('No database'));
        const transaction = database.transaction(name, 'readwrite');
        change(transaction.objectStore(name));
        transaction.oncomplete = resolve;
        transaction.onerror = transaction.onabort = () => reject(transaction.error);
    });
}

export async function openSounds() {
    try {
        database = await open();
        [sounds, files] = await Promise.all([readAll('sounds'), readAll('files')]);
    } catch (error) { console.warn(error); }
}

export const imported = name => sounds.has(name);
export function sound(name) {
    const blob = sounds.get(name);
    return blob ? blob.arrayBuffer() : Promise.reject(new Error('Not imported'));
}

export const file = name => files.get(name);
export function keepFile(name, blob) {
    files.set(name, blob);
    return write('files', store => store.put(blob, name));
}

/** The game's side of the store. Changed is called when a new import is complete. */
export const soundStore = changed => ({
    storedSounds: () => [...sounds.keys()].join('\n'),
    keepSound: (name, bytes) => { pending.set(name, new Blob([bytes], {type:'audio/wav'})); },
    keepSounds() {
        sounds = new Map(pending);
        pending.clear();
        const saved = write('sounds', store => {
            store.clear();
            for (const [name, blob] of sounds) store.put(blob, name);
        });
        changed(saved);
    }
});
